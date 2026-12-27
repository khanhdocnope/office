//! Đọc bảng tính `.xls` (BIFF/Excel 97–2003), `.xlsb` (Excel Binary) và `.ods`
//! (OpenDocument Spreadsheet) thông qua `calamine` (không cần thêm dependency).

use std::collections::BTreeMap;
use std::fs::File;
use std::io::BufReader;

use calamine::{Data, Ods, Reader, SheetVisible, Xls, Xlsb};
use office_common::{cfb::Cfb, DocSource, OfficeError, OpenContext};
use office_ir::{Cell, CellStyle, DocumentIr, Sheet, SheetDoc, Warning};

use crate::make_sheet_ir;
use crate::styles::{format_cell, ResolvedStyle};

const MAX_ROWS: u32 = 1_048_576;
const MAX_COLS: u32 = 16_384;

pub(crate) fn open_xls(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    // Gói .xls bị mã hóa là container OLE chứa EncryptedPackage/EncryptionInfo
    // thay cho luồng Workbook; nhận diện ở đây để báo Encrypted thay vì lỗi CFB chung.
    if let Ok(bytes) = source.read_all_limited(ctx.limits.max_file_bytes) {
        if let Ok(cfb) = Cfb::open(&bytes) {
            if cfb.has_stream("EncryptedPackage") || cfb.has_stream("EncryptionInfo") {
                return Err(OfficeError::Encrypted);
            }
        }
    }
    let file = source.open()?;
    let workbook = Xls::new(BufReader::new(file)).map_err(|e| map_calamine_err("xls", e))?;
    open_with_reader("xls", workbook, ctx)
}

pub(crate) fn open_xlsb(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let file = source.open()?;
    let workbook = Xlsb::new(BufReader::new(file)).map_err(|e| map_calamine_err("xlsb", e))?;
    open_with_reader("xlsb", workbook, ctx)
}

pub(crate) fn open_ods(source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
    ctx.cancel.check()?;
    let file = source.open()?;
    let workbook = Ods::new(BufReader::new(file)).map_err(|e| map_calamine_err("ods", e))?;
    open_with_reader("ods", workbook, ctx)
}

fn map_calamine_err(format_label: &str, err: impl std::fmt::Display) -> OfficeError {
    let msg = err.to_string();
    let lower = msg.to_ascii_lowercase();
    if lower.contains("password") || lower.contains("encrypt") || lower.contains("protected") {
        OfficeError::Encrypted
    } else {
        OfficeError::corrupted(format!("{format_label}: {msg}"))
    }
}

fn open_with_reader<R>(
    format_label: &str,
    mut workbook: R,
    ctx: &OpenContext,
) -> Result<DocumentIr, OfficeError>
where
    R: Reader<BufReader<File>>,
    R::Error: std::fmt::Display,
{
    let limits = &ctx.limits;
    let names = workbook.sheet_names();
    if names.is_empty() {
        return Err(OfficeError::corrupted("workbook không có trang tính"));
    }
    if names.len() as u32 > limits.max_sheets {
        return Err(OfficeError::limit(format!(
            "quá nhiều trang tính ({})",
            names.len()
        )));
    }
    let metadata = workbook.sheets_metadata().to_vec();

    let mut sheets: Vec<Sheet> = Vec::with_capacity(names.len());
    let mut warnings: Vec<Warning> = Vec::new();
    for (idx, name) in names.iter().enumerate() {
        ctx.cancel.check()?;
        let hidden = metadata
            .get(idx)
            .or_else(|| metadata.iter().find(|m| &m.name == name))
            .map(|m| matches!(m.visible, SheetVisible::Hidden | SheetVisible::VeryHidden))
            .unwrap_or(false);

        let range = match workbook.worksheet_range(name) {
            Ok(r) => r,
            Err(e) => {
                let err = map_calamine_err(format_label, e);
                if matches!(err, OfficeError::Encrypted) {
                    return Err(err);
                }
                warnings.push(Warning::new(
                    "sheet_unreadable",
                    format!("không đọc được trang tính {name}: {err}"),
                ));
                continue;
            }
        };

        let (start_r, start_c) = range.start().unwrap_or((0, 0));
        let mut cells: BTreeMap<(u32, u32), Cell> = BTreeMap::new();
        let mut max_r: u32 = 0;
        let mut max_c: u32 = 0;
        let mut saw_cell = false;

        for (rel_r, rel_c, data) in range.used_cells() {
            ctx.cancel.check()?;
            if matches!(data, Data::Empty) {
                continue;
            }
            let r = start_r.saturating_add(rel_r as u32);
            let c = start_c.saturating_add(rel_c as u32);
            if r >= MAX_ROWS || c >= MAX_COLS {
                return Err(OfficeError::limit(format!(
                    "trang tính {name} có ô nằm ngoài giới hạn bảng tính"
                )));
            }
            if cells.len() as u64 >= limits.max_cells_per_sheet {
                return Err(OfficeError::limit(format!(
                    "trang tính {name} vượt giới hạn {} ô",
                    limits.max_cells_per_sheet
                )));
            }
            saw_cell = true;
            max_r = max_r.max(r);
            max_c = max_c.max(c);
            let (value, display) = format_cell(data, &ResolvedStyle::default(), false);
            cells.insert(
                (r, c),
                Cell {
                    value,
                    display,
                    style: CellStyle::default(),
                    formula: None,
                },
            );
        }

        let (rows, cols) = if saw_cell {
            (max_r.saturating_add(1), max_c.saturating_add(1))
        } else {
            (0, 0)
        };

        sheets.push(Sheet {
            name: name.clone(),
            hidden,
            rows,
            cols,
            col_widths: BTreeMap::new(),
            row_heights: BTreeMap::new(),
            default_col_width: 84.0,
            default_row_height: 22.0,
            frozen_rows: 0,
            frozen_cols: 0,
            merges: Vec::new(),
            cells,
        });
    }

    if sheets.is_empty() {
        return Err(OfficeError::corrupted("không có trang tính nào đọc được"));
    }

    if matches!(format_label, "xls" | "xlsb" | "ods") {
        warnings.push(Warning::new(
            "spreadsheet_basic",
            format!(
                "Định dạng .{format_label} hiển thị giá trị ô và trang tính cơ bản (chưa giữ đầy đủ màu sắc/ô gộp như .xlsx)."
            ),
        ));
    }

    Ok(make_sheet_ir(
        format_label,
        SheetDoc {
            sheets,
            date1904: false,
        },
        warnings,
    ))
}
