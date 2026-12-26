//! Tính viewport bảng tính: kích thước dòng/cột, ô hiển thị, ô gộp.

use office_ir::{HAlign, MergeRange, Sheet, VAlign};
use serde::Serialize;

pub const MAX_VIEWPORT_ROWS: u32 = 400;
pub const MAX_VIEWPORT_COLS: u32 = 200;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellDto {
    pub r: u32,
    pub c: u32,
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub size: f32,
    /// RGB `0xRRGGBB`.
    pub color: Option<u32>,
    /// RGB `0xRRGGBB`.
    pub bg: Option<u32>,
    pub ha: &'static str,
    pub va: &'static str,
    pub wrap: bool,
    pub border: u8,
    pub rs: u32,
    pub cs: u32,
    pub covered: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportDto {
    pub r0: u32,
    pub c0: u32,
    pub row_heights: Vec<f32>,
    pub col_widths: Vec<f32>,
    pub frozen_rows: u32,
    pub frozen_cols: u32,
    pub total_rows: u32,
    pub total_cols: u32,
    pub cells: Vec<CellDto>,
}

fn ha_str(h: Option<HAlign>) -> &'static str {
    match h {
        Some(HAlign::Center) => "center",
        Some(HAlign::Right) => "right",
        _ => "left",
    }
}

fn va_str(v: Option<VAlign>) -> &'static str {
    match v {
        Some(VAlign::Top) => "top",
        Some(VAlign::Bottom) => "bottom",
        _ => "center",
    }
}

fn covers(m: &MergeRange, r: u32, c: u32) -> bool {
    r >= m.r0 && r <= m.r1 && c >= m.c0 && c <= m.c1
}

fn intersects(m: &MergeRange, r0: u32, r1: u32, c0: u32, c1: u32) -> bool {
    m.r0 <= r1 && m.r1 >= r0 && m.c0 <= c1 && m.c1 >= c0
}

/// Trả về viewport cho vùng `[r0..=r1] × [c0..=c1]` (đã cắt theo giới hạn và kích thước trang).
pub fn viewport(sheet: &Sheet, r0: u32, r1: u32, c0: u32, c1: u32) -> ViewportDto {
    let total_rows = sheet.rows;
    let total_cols = sheet.cols;
    let default_row_h = if sheet.default_row_height > 0.0 {
        sheet.default_row_height
    } else {
        22.0
    };
    let default_col_w = if sheet.default_col_width > 0.0 {
        sheet.default_col_width
    } else {
        64.0
    };

    if total_rows == 0 || total_cols == 0 {
        return ViewportDto {
            r0: 0,
            c0: 0,
            row_heights: Vec::new(),
            col_widths: Vec::new(),
            frozen_rows: 0,
            frozen_cols: 0,
            total_rows,
            total_cols,
            cells: Vec::new(),
        };
    }

    let r0 = r0.min(total_rows - 1);
    let r1 = r1
        .min(total_rows - 1)
        .min(r0.saturating_add(MAX_VIEWPORT_ROWS - 1));
    let c0 = c0.min(total_cols - 1);
    let c1 = c1
        .min(total_cols - 1)
        .min(c0.saturating_add(MAX_VIEWPORT_COLS - 1));

    let row_heights: Vec<f32> = (r0..=r1)
        .map(|r| sheet.row_heights.get(&r).copied().unwrap_or(default_row_h))
        .collect();
    let col_widths: Vec<f32> = (c0..=c1)
        .map(|c| sheet.col_widths.get(&c).copied().unwrap_or(default_col_w))
        .collect();

    let merges: Vec<&MergeRange> = sheet
        .merges
        .iter()
        .filter(|m| intersects(m, r0, r1, c0, c1))
        .collect();

    let mut cells = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            let merge = merges.iter().find(|m| covers(m, r, c));
            if let Some(m) = merge {
                let origin = (r == m.r0 && c == m.c0);
                if origin {
                    let cell = sheet.cells.get(&(r, c));
                    let mut dto = cell_to_dto(r, c, cell);
                    dto.rs = m.r1 - m.r0 + 1;
                    dto.cs = m.c1 - m.c0 + 1;
                    cells.push(dto);
                } else {
                    // Ô bị gộp: chỉ giữ nền/viền để vẽ tiếp phần gộp.
                    let origin_style = sheet.cells.get(&(m.r0, m.c0)).map(|c| c.style.clone());
                    let (bg, border) = match origin_style {
                        Some(st) => (st.fill, st.borders),
                        None => (None, 0),
                    };
                    cells.push(CellDto {
                        r,
                        c,
                        text: String::new(),
                        bold: false,
                        italic: false,
                        underline: false,
                        size: 11.0,
                        color: None,
                        bg,
                        ha: "left",
                        va: "center",
                        wrap: false,
                        border,
                        rs: 1,
                        cs: 1,
                        covered: true,
                    });
                }
                continue;
            }
            if let Some(cell) = sheet.cells.get(&(r, c)) {
                if cell.display.is_empty() && cell.style.fill.is_none() && cell.style.borders == 0 {
                    continue;
                }
                cells.push(cell_to_dto(r, c, Some(cell)));
            }
        }
    }

    ViewportDto {
        r0,
        c0,
        row_heights,
        col_widths,
        frozen_rows: sheet.frozen_rows.min(total_rows),
        frozen_cols: sheet.frozen_cols.min(total_cols),
        total_rows,
        total_cols,
        cells,
    }
}

fn cell_to_dto(r: u32, c: u32, cell: Option<&office_ir::Cell>) -> CellDto {
    match cell {
        Some(cell) => CellDto {
            r,
            c,
            text: cell.display.clone(),
            bold: cell.style.bold,
            italic: cell.style.italic,
            underline: cell.style.underline,
            size: cell.style.size_pt.unwrap_or(11.0),
            color: cell.style.color,
            bg: cell.style.fill,
            ha: ha_str(cell.style.h_align),
            va: va_str(cell.style.v_align),
            wrap: cell.style.wrap,
            border: cell.style.borders,
            rs: 1,
            cs: 1,
            covered: false,
        },
        None => CellDto {
            r,
            c,
            text: String::new(),
            bold: false,
            italic: false,
            underline: false,
            size: 11.0,
            color: None,
            bg: None,
            ha: "left",
            va: "center",
            wrap: false,
            border: 0,
            rs: 1,
            cs: 1,
            covered: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_ir::{Cell, CellStyle, CellValue, Sheet};
    use std::collections::BTreeMap;

    fn sample_sheet() -> Sheet {
        let mut cells = BTreeMap::new();
        cells.insert(
            (0, 0),
            Cell {
                value: CellValue::Text("A".into()),
                display: "A".into(),
                style: CellStyle {
                    bold: true,
                    ..Default::default()
                },
                formula: None,
            },
        );
        cells.insert(
            (0, 1),
            Cell {
                value: CellValue::Number(2.0),
                display: "2".into(),
                style: CellStyle::default(),
                formula: None,
            },
        );
        let mut sheet = Sheet {
            name: "Sheet1".into(),
            rows: 100_000,
            cols: 10,
            cells,
            col_widths: BTreeMap::from([(1, 120.0)]),
            row_heights: BTreeMap::from([(0, 30.0)]),
            default_col_width: 64.0,
            default_row_height: 22.0,
            ..Default::default()
        };
        sheet.merges.push(MergeRange {
            r0: 0,
            c0: 0,
            r1: 1,
            c1: 0,
        });
        sheet
    }

    #[test]
    fn viewport_has_sizes_and_merge_spans() {
        let sheet = sample_sheet();
        let vp = viewport(&sheet, 0, 5, 0, 3);
        assert_eq!(vp.row_heights.len(), 6);
        assert_eq!(vp.col_widths[1], 120.0);
        assert_eq!(vp.row_heights[0], 30.0);
        let a1 = vp.cells.iter().find(|c| c.r == 0 && c.c == 0).unwrap();
        assert_eq!(a1.text, "A");
        assert_eq!(a1.rs, 2);
        assert_eq!(a1.cs, 1);
        assert!(a1.bold);
        let a2 = vp.cells.iter().find(|c| c.r == 1 && c.c == 0).unwrap();
        assert!(a2.covered);
        assert_eq!(vp.total_rows, 100_000);
    }

    #[test]
    fn viewport_clamps_large_requests() {
        let sheet = sample_sheet();
        let vp = viewport(&sheet, 0, 1_000_000, 0, 1_000_000);
        assert!(vp.row_heights.len() as u32 <= MAX_VIEWPORT_ROWS);
        assert!(vp.col_widths.len() as u32 <= MAX_VIEWPORT_COLS);
    }
}
