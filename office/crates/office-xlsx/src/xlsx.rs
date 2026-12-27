//! Đọc workbook XLSX/XLSM: giá trị ô qua calamine, style/merge/kích thước/freeze
//! và công thức gốc qua XML thô có giới hạn.

use std::collections::{BTreeMap, HashMap};
use std::io::BufReader;

use calamine::{Data, Reader, Xlsx};
use office_common::{
    attr, child, children_named, open_zip, parse_xml, read_xml_entry, CancellationToken, DocSource,
    Limits, OfficeError, OpenContext,
};
use office_ir::{Cell, CellStyle, CellValue, DocumentIr, MergeRange, Sheet, SheetDoc, Warning};

use crate::make_sheet_ir;
use crate::styles::{format_cell, parse_styles, Styles};

const MAX_ROWS: u32 = 1_048_576;
const MAX_COLS: u32 = 16_384;
const MAX_COL_DECL: u32 = 512;
const MAX_MERGES: usize = 200_000;

#[derive(Debug, Default)]
struct WorkbookSheet {
    name: String,
    rel_id: String,
    hidden: bool,
}

#[derive(Debug, Default)]
struct SheetMeta {
    styles: HashMap<(u32, u32), u32>,
    formulas: HashMap<(u32, u32), String>,
    row_heights: BTreeMap<u32, f32>,
    col_widths: BTreeMap<u32, f32>,
    default_row_height: Option<f32>,
    default_col_width: Option<f32>,
    merges: Vec<MergeRange>,
    frozen_rows: u32,
    frozen_cols: u32,
    max_row: Option<u32>,
    max_col: Option<u32>,
}

pub(crate) fn open_xlsx(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let limits = &ctx.limits;
    let head = source.read_head(8)?;
    if head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        // OLE2: .xls cũ hoặc OOXML đã mã hóa/mật khẩu.
        let is_xls = source
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("xls"))
            .unwrap_or(false);
        if is_xls {
            return Err(OfficeError::Unsupported {
                hint: Some("tệp .xls cũ chưa hỗ trợ; hãy chuyển sang .xlsx".into()),
            });
        }
        return Err(OfficeError::Encrypted);
    }
    let mut archive = open_zip(source, limits)?;
    let wb_text = read_xml_entry(&mut archive, "xl/workbook.xml", limits, &ctx.cancel)?
        .ok_or_else(|| OfficeError::corrupted("thiếu xl/workbook.xml"))?;
    let (date1904, wb_sheets) = parse_workbook(&wb_text, limits)?;
    if wb_sheets.is_empty() {
        return Err(OfficeError::corrupted("workbook không có trang tính"));
    }
    if wb_sheets.len() as u32 > limits.max_sheets {
        return Err(OfficeError::limit(format!(
            "quá nhiều trang tính ({})",
            wb_sheets.len()
        )));
    }
    let rels = match read_xml_entry(
        &mut archive,
        "xl/_rels/workbook.xml.rels",
        limits,
        &ctx.cancel,
    )? {
        Some(text) => parse_rels(&text, limits)?,
        None => HashMap::new(),
    };
    let styles = match read_xml_entry(&mut archive, "xl/styles.xml", limits, &ctx.cancel)? {
        Some(text) => parse_styles(&text, limits)?,
        None => Styles::default(),
    };

    let file = source.open()?;
    let mut workbook = Xlsx::new(BufReader::new(file))
        .map_err(|e| OfficeError::corrupted(format!("xlsx: {e}")))?;
    let names = workbook.sheet_names();
    if names.is_empty() {
        return Err(OfficeError::corrupted("workbook không có trang tính"));
    }

    let mut sheets: Vec<Sheet> = Vec::new();
    let mut warnings: Vec<Warning> = Vec::new();
    let mut any_formula = false;
    for (idx, name) in names.iter().enumerate() {
        ctx.cancel.check()?;
        let meta_sheet = wb_sheets
            .get(idx)
            .or_else(|| wb_sheets.iter().find(|s| &s.name == name));
        let hidden = meta_sheet.map(|s| s.hidden).unwrap_or(false);
        let rel_id = meta_sheet.map(|s| s.rel_id.as_str()).unwrap_or("");
        let path = rels
            .get(rel_id)
            .cloned()
            .unwrap_or_else(|| format!("xl/worksheets/sheet{}.xml", idx + 1));
        let values = match read_values(&mut workbook, name, limits, &ctx.cancel) {
            Ok(values) => values,
            Err(ReadError::Office(e)) => return Err(e),
            Err(ReadError::Sheet(e)) => {
                warnings.push(Warning::new(
                    "sheet_unreadable",
                    format!("không đọc được trang tính {name}: {e}"),
                ));
                continue;
            }
        };
        let sheet_meta = match read_xml_entry(&mut archive, &path, limits, &ctx.cancel)? {
            Some(text) => parse_worksheet(&text, limits)?,
            None => SheetMeta::default(),
        };
        let (sheet, has_formula) = build_sheet(
            name.clone(),
            hidden,
            &values,
            sheet_meta,
            &styles,
            date1904,
            limits,
            &ctx.cancel,
        )?;
        any_formula |= has_formula;
        sheets.push(sheet);
    }
    if sheets.is_empty() {
        return Err(OfficeError::corrupted("không có trang tính nào đọc được"));
    }
    if any_formula {
        warnings.push(Warning::new(
            "formula_cached",
            "Công thức chỉ hiển thị theo giá trị đã lưu, không tính lại",
        ));
    }
    Ok(make_sheet_ir(
        "xlsx",
        SheetDoc { sheets, date1904 },
        warnings,
    ))
}

fn parse_workbook(text: &str, limits: &Limits) -> Result<(bool, Vec<WorkbookSheet>), OfficeError> {
    let doc = parse_xml(text, limits)?;
    let root = doc.root_element();
    let date1904 = child(root, "workbookPr")
        .and_then(|n| attr(n, "date1904"))
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let mut sheets: Vec<WorkbookSheet> = Vec::new();
    if let Some(s) = child(root, "sheets") {
        for node in children_named(s, "sheet") {
            let name = attr(node, "name").unwrap_or("Sheet").to_string();
            let rel_id = attr(node, "id").unwrap_or("").to_string();
            let state = attr(node, "state").unwrap_or("visible");
            let hidden = !state.eq_ignore_ascii_case("visible");
            sheets.push(WorkbookSheet {
                name,
                rel_id,
                hidden,
            });
        }
    }
    Ok((date1904, sheets))
}

fn parse_rels(text: &str, limits: &Limits) -> Result<HashMap<String, String>, OfficeError> {
    let doc = parse_xml(text, limits)?;
    let mut map = HashMap::new();
    for rel in doc.root_element().children() {
        if !rel.is_element() || rel.tag_name().name() != "Relationship" {
            continue;
        }
        if let (Some(id), Some(target)) = (attr(rel, "Id"), attr(rel, "Target")) {
            map.insert(id.to_string(), normalize_zip_path(target));
        }
    }
    Ok(map)
}

fn normalize_zip_path(target: &str) -> String {
    let absolute = target.trim().starts_with('/');
    let trimmed = target.trim().trim_start_matches('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in trimmed.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    if absolute || joined.is_empty() || joined.starts_with("xl/") {
        joined
    } else {
        format!("xl/{joined}")
    }
}

fn parse_worksheet(text: &str, limits: &Limits) -> Result<SheetMeta, OfficeError> {
    let doc = parse_xml(text, limits)?;
    let root = doc.root_element();
    let mut meta = SheetMeta::default();
    if let Some(fmt) = child(root, "sheetFormatPr") {
        meta.default_row_height = attr(fmt, "defaultRowHeight")
            .and_then(|v| v.parse::<f32>().ok())
            .map(points_to_dp);
        meta.default_col_width = attr(fmt, "defaultColWidth")
            .and_then(|v| v.parse::<f32>().ok())
            .map(chars_to_dp);
    }
    if let Some(cols) = child(root, "cols") {
        for col in children_named(cols, "col") {
            let min = attr(col, "min")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let max = attr(col, "max")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(min);
            if min == 0 {
                continue;
            }
            let hidden = attr(col, "hidden")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            let width = attr(col, "width")
                .and_then(|v| v.parse::<f32>().ok())
                .map(chars_to_dp)
                .unwrap_or(64.0);
            let width_dp = if hidden { 0.0 } else { width };
            let first = min - 1;
            let last = max
                .saturating_sub(1)
                .min(first.saturating_add(MAX_COL_DECL));
            for c in first..=last {
                meta.col_widths.insert(c, width_dp);
            }
        }
    }
    if let Some(sd) = child(root, "sheetData") {
        let mut last_row = 0u32;
        for row in children_named(sd, "row") {
            let r1 = attr(row, "r")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(last_row + 1);
            last_row = r1;
            let r = r1.saturating_sub(1);
            let hidden_row = attr(row, "hidden")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            if hidden_row {
                meta.row_heights.insert(r, 0.0);
            } else if let Some(ht) = attr(row, "ht").and_then(|v| v.parse::<f32>().ok()) {
                meta.row_heights.insert(r, points_to_dp(ht));
            }
            meta.max_row = Some(meta.max_row.map_or(r, |m| m.max(r)));
            for cell in children_named(row, "c") {
                let Some((cr, cc)) = attr(cell, "r").and_then(parse_a1) else {
                    continue;
                };
                let s = attr(cell, "s")
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                meta.styles.insert((cr, cc), s);
                meta.max_row = Some(meta.max_row.map_or(cr, |m| m.max(cr)));
                meta.max_col = Some(meta.max_col.map_or(cc, |m| m.max(cc)));
                if let Some(f) = child(cell, "f") {
                    let text: String = f
                        .descendants()
                        .filter(|n| n.is_text())
                        .filter_map(|n| n.text())
                        .collect();
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        meta.formulas.insert((cr, cc), trimmed.to_string());
                    }
                }
            }
        }
    }
    if let Some(mc) = child(root, "mergeCells") {
        for m in children_named(mc, "mergeCell") {
            if meta.merges.len() >= MAX_MERGES {
                break;
            }
            let Some(range) = attr(m, "ref") else {
                continue;
            };
            let Some((a, b)) = range.split_once(':') else {
                continue;
            };
            if let (Some((r0, c0)), Some((r1, c1))) = (parse_a1(a), parse_a1(b)) {
                if r1 >= r0 && c1 >= c0 {
                    meta.merges.push(MergeRange { r0, c0, r1, c1 });
                    meta.max_row = Some(meta.max_row.map_or(r1, |m| m.max(r1)));
                    meta.max_col = Some(meta.max_col.map_or(c1, |m| m.max(c1)));
                }
            }
        }
    }
    if let Some(view) = child(root, "sheetViews").and_then(|sv| child(sv, "sheetView")) {
        if let Some(pane) = child(view, "pane") {
            let state = attr(pane, "state").unwrap_or("");
            if state.starts_with("frozen") {
                meta.frozen_cols = attr(pane, "xSplit")
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|v| v.round().max(0.0) as u32)
                    .unwrap_or(0);
                meta.frozen_rows = attr(pane, "ySplit")
                    .and_then(|v| v.parse::<f32>().ok())
                    .map(|v| v.round().max(0.0) as u32)
                    .unwrap_or(0);
            }
        }
    }
    Ok(meta)
}

fn parse_a1(s: &str) -> Option<(u32, u32)> {
    let mut col: u32 = 0;
    let mut row: u32 = 0;
    let mut saw_col = false;
    let mut saw_row = false;
    for ch in s.chars() {
        if ch == '$' {
            continue;
        }
        if ch.is_ascii_alphabetic() {
            if saw_row {
                return None;
            }
            saw_col = true;
            let digit = (ch.to_ascii_uppercase() as u32).checked_sub(64)?;
            col = col.checked_mul(26)?.checked_add(digit)?;
        } else if ch.is_ascii_digit() {
            saw_row = true;
            row = row
                .checked_mul(10)?
                .checked_add((ch as u32).checked_sub('0' as u32)?)?;
        } else {
            return None;
        }
    }
    if !saw_col || !saw_row || row == 0 || col == 0 {
        return None;
    }
    Some((row - 1, col - 1))
}

fn points_to_dp(pt: f32) -> f32 {
    if pt.is_finite() {
        (pt * 4.0 / 3.0).clamp(0.0, 4096.0)
    } else {
        20.0
    }
}

fn chars_to_dp(chars: f32) -> f32 {
    if chars.is_finite() {
        (chars * 7.0 + 5.0).clamp(0.0, 2048.0)
    } else {
        64.0
    }
}

#[allow(clippy::too_many_arguments)]
fn build_sheet(
    name: String,
    hidden: bool,
    values: &BTreeMap<(u32, u32), Data>,
    meta: SheetMeta,
    styles: &Styles,
    date1904: bool,
    limits: &Limits,
    cancel: &CancellationToken,
) -> Result<(Sheet, bool), OfficeError> {
    let mut rows = values.keys().map(|k| k.0 + 1).max().unwrap_or(0);
    let mut cols = values.keys().map(|k| k.1 + 1).max().unwrap_or(0);
    if let Some(m) = meta.max_row {
        rows = rows.max(m.saturating_add(1));
    }
    if let Some(m) = meta.max_col {
        cols = cols.max(m.saturating_add(1));
    }
    for m in &meta.merges {
        rows = rows.max(m.r1.saturating_add(1));
        cols = cols.max(m.c1.saturating_add(1));
    }
    if let Some((&max_r, _)) = meta.row_heights.iter().next_back() {
        rows = rows.max(max_r.saturating_add(1));
    }
    if let Some((&max_c, _)) = meta.col_widths.iter().next_back() {
        cols = cols.max(max_c.saturating_add(1));
    }
    if rows > MAX_ROWS || cols > MAX_COLS {
        return Err(OfficeError::limit(format!(
            "trang tính {name} có {rows} dòng × {cols} cột, vượt giới hạn bảng tính"
        )));
    }
    if rows == 0 || cols == 0 {
        rows = 0;
        cols = 0;
    }

    let mut cells: BTreeMap<(u32, u32), Cell> = BTreeMap::new();
    let mut count: u64 = 0;
    for (&(r, c), data) in values {
        cancel.check()?;
        let style_idx = meta.styles.get(&(r, c)).copied().unwrap_or(0);
        let formula = meta.formulas.get(&(r, c));
        let is_empty = matches!(data, Data::Empty);
        if is_empty && style_idx == 0 && formula.is_none() {
            continue;
        }
        count += 1;
        if count > limits.max_cells_per_sheet {
            return Err(OfficeError::limit(format!(
                "trang tính {name} vượt giới hạn {} ô",
                limits.max_cells_per_sheet
            )));
        }
        let resolved = styles.resolve(style_idx);
        let (value, display) = if is_empty {
            (CellValue::Empty, String::new())
        } else {
            format_cell(data, &resolved, date1904)
        };
        cells.insert(
            (r, c),
            Cell {
                value,
                display,
                style: resolved.cell,
                formula: formula.map(|f| format!("={f}")),
            },
        );
    }
    for (&(r, c), &style_idx) in &meta.styles {
        if cells.contains_key(&(r, c)) {
            continue;
        }
        count += 1;
        if count > limits.max_cells_per_sheet {
            return Err(OfficeError::limit(format!(
                "trang tính {name} vượt giới hạn {} ô",
                limits.max_cells_per_sheet
            )));
        }
        let resolved = styles.resolve(style_idx);
        let formula = meta.formulas.get(&(r, c)).map(|f| format!("={f}"));
        cells.insert(
            (r, c),
            Cell {
                value: CellValue::Empty,
                display: String::new(),
                style: resolved.cell,
                formula,
            },
        );
    }
    for (&(r, c), f) in &meta.formulas {
        if cells.contains_key(&(r, c)) {
            continue;
        }
        count += 1;
        if count > limits.max_cells_per_sheet {
            return Err(OfficeError::limit(format!(
                "trang tính {name} vượt giới hạn {} ô",
                limits.max_cells_per_sheet
            )));
        }
        cells.insert(
            (r, c),
            Cell {
                value: CellValue::Empty,
                display: String::new(),
                style: CellStyle::default(),
                formula: Some(format!("={f}")),
            },
        );
    }

    let default_row_height = meta.default_row_height.filter(|v| *v > 0.0).unwrap_or(20.0);
    let default_col_width = meta.default_col_width.filter(|v| *v > 0.0).unwrap_or(64.0);
    let sheet = Sheet {
        name,
        hidden,
        rows,
        cols,
        col_widths: meta.col_widths,
        row_heights: meta.row_heights,
        default_col_width,
        default_row_height,
        frozen_rows: meta.frozen_rows.min(rows),
        frozen_cols: meta.frozen_cols.min(cols),
        merges: meta.merges,
        cells,
    };
    Ok((sheet, !meta.formulas.is_empty()))
}

enum ReadError {
    Office(OfficeError),
    Sheet(String),
}

/// Đọc ô theo luồng, dạng thưa. Không dùng `worksheet_range` vì calamine cấp phát cả
/// hình chữ nhật bao quanh: hai ô ở hai góc trang đủ làm hết bộ nhớ.
fn read_values(
    workbook: &mut Xlsx<BufReader<std::fs::File>>,
    name: &str,
    limits: &Limits,
    cancel: &CancellationToken,
) -> Result<BTreeMap<(u32, u32), Data>, ReadError> {
    let sheet_err = |e: calamine::XlsxError| ReadError::Sheet(e.to_string());
    let mut reader = workbook.worksheet_cells_reader(name).map_err(sheet_err)?;
    let mut values = BTreeMap::new();
    while let Some(cell) = reader.next_cell().map_err(sheet_err)? {
        cancel.check().map_err(ReadError::Office)?;
        let (r, c) = cell.get_position();
        let data = Data::from(cell.get_value().clone());
        if matches!(data, Data::Empty) {
            continue;
        }
        if r >= MAX_ROWS || c >= MAX_COLS {
            return Err(ReadError::Office(OfficeError::limit(format!(
                "trang tính {name} có ô nằm ngoài giới hạn bảng tính"
            ))));
        }
        values.insert((r, c), data);
        if values.len() as u64 > limits.max_cells_per_sheet {
            return Err(ReadError::Office(OfficeError::limit(format!(
                "trang tính {name} vượt giới hạn {} ô",
                limits.max_cells_per_sheet
            ))));
        }
    }
    Ok(values)
}
