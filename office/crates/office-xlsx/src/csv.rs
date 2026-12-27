//! Bộ đọc CSV/TSV thuần Rust: đoán dấu phân cách, trường có ngoặc kép, BOM, giới hạn.

use std::collections::BTreeMap;

use office_common::{decode_text, OfficeError, OpenContext};
use office_ir::{Cell, CellStyle, CellValue, Sheet, SheetDoc};

const MAX_CSV_ROWS: u32 = 1_048_576;
const MAX_CSV_COLS: u32 = 16_384;

pub(crate) fn parse_csv(
    bytes: &[u8],
    prefer_tab: bool,
    ctx: &OpenContext,
) -> Result<SheetDoc, OfficeError> {
    let text = decode_text(bytes);
    let delimiter = if prefer_tab {
        '\t'
    } else {
        detect_delimiter(&text)
    };
    let records = parse_records(&text, delimiter, ctx)?;
    let rows = records.len() as u32;
    let mut cols = 0u32;
    for rec in &records {
        cols = cols.max(rec.len() as u32);
    }
    if rows > MAX_CSV_ROWS || cols > MAX_CSV_COLS {
        return Err(OfficeError::limit(format!(
            "CSV có {rows} dòng × {cols} cột, vượt giới hạn bảng tính"
        )));
    }
    let mut cells = BTreeMap::new();
    let mut count: u64 = 0;
    for (r, rec) in records.iter().enumerate() {
        for (c, field) in rec.iter().enumerate() {
            if field.is_empty() {
                continue;
            }
            count += 1;
            if count > ctx.limits.max_cells_per_sheet {
                return Err(OfficeError::limit(format!(
                    "CSV vượt giới hạn {} ô mỗi trang",
                    ctx.limits.max_cells_per_sheet
                )));
            }
            let value = parse_csv_value(field);
            let display = match &value {
                CellValue::Number(_) => field.trim().to_string(),
                _ => field.clone(),
            };
            cells.insert(
                (r as u32, c as u32),
                Cell {
                    value,
                    display,
                    style: CellStyle::default(),
                    formula: None,
                },
            );
        }
    }
    let sheet = Sheet {
        name: "CSV".to_string(),
        hidden: false,
        rows,
        cols,
        col_widths: BTreeMap::new(),
        row_heights: BTreeMap::new(),
        default_col_width: 96.0,
        default_row_height: 22.0,
        frozen_rows: 0,
        frozen_cols: 0,
        merges: Vec::new(),
        cells,
    };
    Ok(SheetDoc {
        sheets: vec![sheet],
        date1904: false,
    })
}

fn detect_delimiter(text: &str) -> char {
    let mut counts = [0usize; 4];
    let candidates = [',', ';', '\t', '|'];
    let mut in_quotes = false;
    for ch in text.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '\n' | '\r' if !in_quotes => break,
            _ if !in_quotes => {
                for (i, cand) in candidates.iter().enumerate() {
                    if ch == *cand {
                        counts[i] += 1;
                    }
                }
            }
            _ => {}
        }
    }
    let mut best = 0usize;
    for i in 1..counts.len() {
        if counts[i] > counts[best] {
            best = i;
        }
    }
    if counts[best] == 0 {
        ','
    } else {
        candidates[best]
    }
}

fn parse_records(
    text: &str,
    delimiter: char,
    ctx: &OpenContext,
) -> Result<Vec<Vec<String>>, OfficeError> {
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut chars = text.chars().peekable();
    let mut processed: u64 = 0;
    while let Some(ch) = chars.next() {
        processed += 1;
        if processed.is_multiple_of(65_536) {
            ctx.cancel.check()?;
        }
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    processed += 1;
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if ch == '"' && !field_started {
            in_quotes = true;
            field_started = true;
        } else if ch == delimiter {
            record.push(std::mem::take(&mut field));
            field_started = false;
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if field_started || !field.is_empty() || !record.is_empty() {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            field_started = false;
            if records.len() as u32 > MAX_CSV_ROWS {
                return Err(OfficeError::limit("CSV quá nhiều dòng"));
            }
        } else {
            field.push(ch);
            field_started = true;
        }
    }
    if field_started || !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    Ok(records)
}

fn parse_csv_value(raw: &str) -> CellValue {
    let s = raw.trim();
    if s.is_empty() {
        return CellValue::Text(String::new());
    }
    if s == "TRUE" || s == "true" {
        return CellValue::Bool(true);
    }
    if s == "FALSE" || s == "false" {
        return CellValue::Bool(false);
    }
    // Số thập phân kiểu đơn giản (dùng dấu chấm); giữ nguyên chuỗi có số 0 đứng đầu.
    let has_leading_zero = s.len() > 1
        && ((s.starts_with('0') && !s.starts_with("0."))
            || s.starts_with("-0") && !s.starts_with("-0."));
    if !has_leading_zero {
        if let Ok(n) = s.parse::<f64>() {
            if n.is_finite() {
                return CellValue::Number(n);
            }
        }
    }
    CellValue::Text(raw.to_string())
}
