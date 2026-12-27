//! Bộ đọc bảng tính cho Noffice: XLSX/XLSM (`XlsxHandler`) và CSV/TSV (`CsvHandler`).
//!
//! - XLSX: giá trị ô, chuỗi chia sẻ, boolean, lỗi, ngày tháng lấy qua `calamine`
//!   (chỉ đọc giá trị cache của công thức, không đánh giá công thức); style, viền,
//!   nền, căn lề, gộp ô, độ rộng cột/chiều cao dòng, ẩn/hiện, freeze, ngày 1904 đọc
//!   bổ sung từ XML thô bằng `roxmltree` có giới hạn nút.
//! - CSV: bộ đọc thuần, đoán dấu phân cách (`,` `;` tab `|`), hỗ trợ BOM UTF-8/UTF-16,
//!   trường có ngoặc kép nhiều dòng; một trang tính.

use std::sync::Arc;

use office_common::{DocSource, FormatHandler, OfficeError, OpenContext, OpenHint, ProbeResult};
use office_ir::{DocumentBody, DocumentIr, DocumentMeta, SheetDoc, SCHEMA_VERSION};

#[cfg(feature = "sheet-calamine")]
mod other;
#[cfg(feature = "sheet-calamine")]
mod styles;
#[cfg(feature = "sheet-calamine")]
mod xlsx;

mod csv;

/// Handler XLSX/XLSM.
pub struct XlsxHandler;

impl FormatHandler for XlsxHandler {
    fn id(&self) -> &'static str {
        "xlsx"
    }

    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["xlsx", "xlsm"]) {
            return ProbeResult::Strong;
        }
        if let Ok(head) = source.read_head(8) {
            if head.starts_with(&[0x50, 0x4B, 0x03, 0x04]) {
                // Zip nhưng không rõ phần mở rộng: thử mở như OOXML (Weak).
                return ProbeResult::Weak;
            }
        }
        ProbeResult::NoMatch
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        #[cfg(feature = "sheet-calamine")]
        {
            xlsx::open_xlsx(source, ctx)
        }
        #[cfg(not(feature = "sheet-calamine"))]
        {
            let _ = source;
            Err(OfficeError::Unsupported {
                hint: Some("chưa bật engine đọc XLSX (cờ sheet-calamine)".into()),
            })
        }
    }
}

/// Handler XLS (Excel 97–2003 BIFF).
pub struct XlsHandler;

impl FormatHandler for XlsHandler {
    fn id(&self) -> &'static str {
        "xls"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["xls"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        #[cfg(feature = "sheet-calamine")]
        {
            other::open_xls(source, ctx)
        }
        #[cfg(not(feature = "sheet-calamine"))]
        {
            let _ = source;
            Err(OfficeError::Unsupported {
                hint: Some("chưa bật engine đọc XLS (cờ sheet-calamine)".into()),
            })
        }
    }
}

/// Handler XLSB (Excel Binary Workbook).
pub struct XlsbHandler;

impl FormatHandler for XlsbHandler {
    fn id(&self) -> &'static str {
        "xlsb"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["xlsb"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        #[cfg(feature = "sheet-calamine")]
        {
            other::open_xlsb(source, ctx)
        }
        #[cfg(not(feature = "sheet-calamine"))]
        {
            let _ = source;
            Err(OfficeError::Unsupported {
                hint: Some("chưa bật engine đọc XLSB (cờ sheet-calamine)".into()),
            })
        }
    }
}

/// Handler ODS (OpenDocument Spreadsheet).
pub struct OdsHandler;

impl FormatHandler for OdsHandler {
    fn id(&self) -> &'static str {
        "ods"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["ods"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        #[cfg(feature = "sheet-calamine")]
        {
            other::open_ods(source, ctx)
        }
        #[cfg(not(feature = "sheet-calamine"))]
        {
            let _ = source;
            Err(OfficeError::Unsupported {
                hint: Some("chưa bật engine đọc ODS (cờ sheet-calamine)".into()),
            })
        }
    }
}

/// Handler CSV/TSV.
pub struct CsvHandler;

impl FormatHandler for CsvHandler {
    fn id(&self) -> &'static str {
        "csv"
    }

    fn probe(&self, _source: &DocSource, hint: &OpenHint) -> ProbeResult {
        if hint.ext_is(&["csv", "tsv"]) {
            ProbeResult::Strong
        } else {
            ProbeResult::NoMatch
        }
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        ctx.cancel.check()?;
        let bytes = source.read_all_limited(ctx.limits.max_text_bytes)?;
        if bytes.is_empty() {
            return Err(OfficeError::corrupted("tệp CSV rỗng"));
        }
        let prefer_tab = matches!(
            source.path().extension().and_then(|e| e.to_str()),
            Some(ext) if ext.eq_ignore_ascii_case("tsv")
        );
        let doc = csv::parse_csv(&bytes, prefer_tab, ctx)?;
        let meta = DocumentMeta {
            source_format: "csv".to_string(),
            sheet_count: Some(doc.sheets.len() as u32),
            ..Default::default()
        };
        Ok(DocumentIr {
            schema_version: SCHEMA_VERSION,
            meta,
            body: DocumentBody::Sheet(doc),
            assets: Default::default(),
        })
    }
}

/// Danh sách handler bảng tính theo thứ tự đăng ký (dùng cho test/registry).
pub fn handlers() -> Vec<Arc<dyn FormatHandler>> {
    vec![
        Arc::new(XlsxHandler),
        Arc::new(XlsHandler),
        Arc::new(XlsbHandler),
        Arc::new(OdsHandler),
        Arc::new(CsvHandler),
    ]
}

pub(crate) fn make_sheet_ir(
    format: &str,
    doc: SheetDoc,
    warnings: Vec<office_ir::Warning>,
) -> DocumentIr {
    let meta = DocumentMeta {
        source_format: format.to_string(),
        sheet_count: Some(doc.sheets.len() as u32),
        warnings,
        ..Default::default()
    };
    DocumentIr {
        schema_version: SCHEMA_VERSION,
        meta,
        body: DocumentBody::Sheet(doc),
        assets: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_common::{CancellationToken, Limits, OpenContext};
    use office_ir::{CellValue, DocumentBody, HAlign, VAlign};

    fn ctx() -> OpenContext {
        OpenContext::new(Limits::default(), CancellationToken::new())
    }

    fn open_bytes(
        handler: &dyn FormatHandler,
        name: &str,
        data: &[u8],
    ) -> Result<DocumentIr, OfficeError> {
        let dir = std::env::temp_dir().join("noffice-xlsx-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = dir.join(format!("{}_{}_{}", std::process::id(), nanos, name));
        std::fs::write(&path, data).unwrap();
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let result = handler.open(&source, &ctx());
        let _ = std::fs::remove_file(&path);
        result
    }

    fn sheet_of(ir: &DocumentIr) -> &office_ir::Sheet {
        match &ir.body {
            DocumentBody::Sheet(doc) => &doc.sheets[0],
            _ => panic!("phải là Sheet"),
        }
    }

    #[test]
    fn probe_uses_extension_and_zip_magic() {
        let dir = std::env::temp_dir().join("noffice-xlsx-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("probe_{}.xlsx", std::process::id()));
        std::fs::write(&path, b"not a zip").unwrap();
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = XlsxHandler;
        assert_eq!(
            handler.probe(&source, &OpenHint::from_name("a.xlsx")),
            ProbeResult::Strong
        );
        assert_eq!(
            handler.probe(&source, &OpenHint::from_name("a.bin")),
            ProbeResult::NoMatch
        );
        let err = handler.open(&source, &ctx()).err().unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn parses_csv_with_quotes_and_vietnamese() {
        let content = "Tên;Giá;Ghi chú\r\n\"Bàn, gỗ\";120000;\"dòng 1\ndòng 2\"\r\nGhế;0.5;\r\n";
        let ir = open_bytes(&CsvHandler, "sample.csv", content.as_bytes()).unwrap();
        assert_eq!(ir.meta.source_format, "csv");
        assert_eq!(ir.meta.sheet_count, Some(1));
        let DocumentBody::Sheet(doc) = &ir.body else {
            panic!("phải là Sheet");
        };
        assert_eq!(doc.sheets.len(), 1);
        let sheet = &doc.sheets[0];
        assert_eq!(sheet.name, "CSV");
        assert_eq!(sheet.rows, 3);
        assert_eq!(sheet.cols, 3);
        let c00 = sheet.cells.get(&(0, 0)).unwrap();
        assert_eq!(c00.display, "Tên");
        let c10 = sheet.cells.get(&(1, 0)).unwrap();
        assert_eq!(c10.display, "Bàn, gỗ");
        assert!(matches!(&c10.value, CellValue::Text(_)));
        let c11 = sheet.cells.get(&(1, 1)).unwrap();
        assert!(matches!(&c11.value, CellValue::Number(n) if (*n - 120000.0).abs() < 1e-6));
        let c12 = sheet.cells.get(&(1, 2)).unwrap();
        assert_eq!(c12.display, "dòng 1\ndòng 2");
        let c21 = sheet.cells.get(&(2, 1)).unwrap();
        assert!(matches!(&c21.value, CellValue::Number(n) if (*n - 0.5).abs() < 1e-9));
    }

    #[test]
    fn csv_bom_and_tab_delimiter() {
        let mut content = vec![0xEF, 0xBB, 0xBF];
        content.extend_from_slice("cột 1\tcột 2\n3\t4\n".as_bytes());
        let ir = open_bytes(&CsvHandler, "sample.tsv", &content).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!(sheet.cells.get(&(0, 0)).unwrap().display, "cột 1");
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "3");
    }

    #[test]
    fn csv_rejects_empty_file() {
        let err = open_bytes(&CsvHandler, "empty.csv", b"").err().unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
    }

    #[test]
    fn csv_fixtures_cover_delimiters_and_edge_cases() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/csv");
        let open = |name: &str| -> DocumentIr {
            let data = std::fs::read(dir.join(name)).unwrap();
            open_bytes(&CsvHandler, name, &data).unwrap()
        };
        let simple = open("simple.csv");
        let sheet = sheet_of(&simple);
        assert_eq!((sheet.rows, sheet.cols), (4, 3));
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "Bàn làm việc");
        assert_eq!(sheet.cells.get(&(1, 2)).unwrap().display, "250000");

        let semi = open("semicolon.csv");
        let sheet = sheet_of(&semi);
        assert_eq!((sheet.rows, sheet.cols), (3, 3));
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "Bàn, gỗ");
        assert!(matches!(
            &sheet.cells.get(&(2, 1)).unwrap().value,
            CellValue::Text(_)
        ));
        assert_eq!(sheet.cells.get(&(2, 1)).unwrap().display, "0,5");

        let multi = open("quoted_multiline.csv");
        let sheet = sheet_of(&multi);
        assert_eq!((sheet.rows, sheet.cols), (3, 2));
        let desc = &sheet.cells.get(&(1, 1)).unwrap().display;
        assert!(desc.contains("Dòng một") && desc.contains("dòng hai"));
        assert!(desc.contains("\"trích dẫn\""));
        assert_eq!(sheet.cells.get(&(2, 0)).unwrap().display, "Ghế \"xoay\"");

        let tab = open("tab.tsv");
        let sheet = sheet_of(&tab);
        assert_eq!((sheet.rows, sheet.cols), (3, 3));
        assert_eq!(sheet.cells.get(&(0, 1)).unwrap().display, "Cột 2");

        let utf16 = open("bom_utf16.csv");
        let sheet = sheet_of(&utf16);
        assert_eq!((sheet.rows, sheet.cols), (3, 3));
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "Bàn");
        assert_eq!(
            sheet.cells.get(&(1, 2)).unwrap().display,
            "Tiếng Việt có dấu"
        );

        let crlf = open("crlf.csv");
        let sheet = sheet_of(&crlf);
        assert_eq!((sheet.rows, sheet.cols), (3, 3));
        assert_eq!(sheet.cells.get(&(2, 0)).unwrap().display, "4");

        let fields = open("empty_fields.csv");
        let sheet = sheet_of(&fields);
        assert_eq!((sheet.rows, sheet.cols), (5, 3));
        assert!(matches!(
            &sheet.cells.get(&(2, 0)).unwrap().value,
            CellValue::Text(t) if t == "007"
        ));
        assert!(matches!(
            &sheet.cells.get(&(2, 1)).unwrap().value,
            CellValue::Bool(true)
        ));
        assert!(matches!(
            &sheet.cells.get(&(3, 0)).unwrap().value,
            CellValue::Number(_)
        ));
        assert_eq!(sheet.cells.get(&(3, 2)).unwrap().display, "1e6");
        assert!(!sheet.cells.contains_key(&(4, 1)));

        let single = open("single_col.csv");
        let sheet = sheet_of(&single);
        assert_eq!((sheet.rows, sheet.cols), (3, 1));

        let pipe = open("pipe.csv");
        let sheet = sheet_of(&pipe);
        assert_eq!((sheet.rows, sheet.cols), (3, 3));
        assert_eq!(sheet.cells.get(&(1, 2)).unwrap().display, "y");

        let quoted = open("quote_only.csv");
        let sheet = sheet_of(&quoted);
        assert_eq!((sheet.rows, sheet.cols), (2, 1));
        assert_eq!(sheet.cells.get(&(0, 0)).unwrap().display, "abc");
    }

    #[test]
    fn opens_all_valid_xlsx_fixtures() {
        let dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/xlsx");
        let names = [
            "align_wrap.xlsx",
            "datatypes.xlsx",
            "dates_1904.xlsx",
            "empty_sheets.xlsx",
            "formatting.xlsx",
            "formulas.xlsx",
            "merges_freeze.xlsx",
            "multisheet.xlsx",
            "numfmts.xlsx",
            "shared_strings.xlsx",
            "single_cell.xlsx",
            "wide_cols.xlsx",
        ];
        for name in names {
            let data = std::fs::read(dir.join(name)).unwrap();
            let ir = open_bytes(&XlsxHandler, name, &data).unwrap();
            assert_eq!(ir.meta.source_format, "xlsx", "{name}");
            assert_eq!(ir.meta.sheet_count, Some(sheet_count(&ir)), "{name}");
            assert!(sheet_count(&ir) > 0, "{name}");
        }
    }

    fn sheet_count(ir: &DocumentIr) -> u32 {
        match &ir.body {
            DocumentBody::Sheet(doc) => doc.sheets.len() as u32,
            _ => 0,
        }
    }

    #[test]
    fn formatting_fixture_has_styles_merges_and_formula_warning() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/formatting.xlsx");
        let ir = open_bytes(&XlsxHandler, "formatting.xlsx", data).unwrap();
        assert!(ir.meta.warnings.iter().any(|w| w.code == "formula_cached"));
        let sheet = sheet_of(&ir);
        assert_eq!(sheet.name, "Báo cáo");
        assert_eq!((sheet.rows, sheet.cols), (6, 4));
        assert_eq!(sheet.merges.len(), 1);
        assert_eq!(
            sheet.merges[0],
            office_ir::MergeRange {
                r0: 0,
                c0: 0,
                r1: 0,
                c1: 2
            }
        );
        let title = sheet.cells.get(&(0, 0)).unwrap();
        assert_eq!(title.display, "Báo cáo bán hàng");
        assert!(title.style.bold);
        assert_eq!(title.style.fill, Some(0xFFFF00));
        assert_eq!(title.style.color, Some(0xC00000));
        assert_eq!(title.style.h_align, Some(HAlign::Center));
        assert_eq!(title.style.v_align, Some(VAlign::Center));
        assert_eq!(title.style.size_pt, Some(14.0));
        let money = sheet.cells.get(&(2, 1)).unwrap();
        assert_eq!(money.display, "120,000₫");
        assert_eq!(money.style.h_align, Some(HAlign::Right));
        assert_eq!(money.style.borders, 15);
        let total = sheet.cells.get(&(5, 1)).unwrap();
        assert_eq!(total.display, "485,000₫");
        assert_eq!(total.formula.as_deref(), Some("=SUM(B3:B5)"));
        let wrap = sheet.cells.get(&(2, 3)).unwrap();
        assert!(wrap.style.italic && wrap.style.underline && wrap.style.wrap);
        assert_eq!(wrap.style.v_align, Some(VAlign::Top));
        assert_eq!(sheet.row_heights.get(&0), Some(&40.0));
        assert_eq!(sheet.col_widths.get(&0), Some(&187.0));
        assert_eq!(sheet.col_widths.get(&1), Some(&89.0));
        assert_eq!(sheet.col_widths.get(&3), Some(&229.0));
        assert_eq!(sheet.default_row_height, 20.0);
        assert_eq!(sheet.default_col_width, 64.01);
    }

    #[test]
    fn numeric_formats_render_currency_percent_and_dates() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/numfmts.xlsx");
        let ir = open_bytes(&XlsxHandler, "numfmts.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!(sheet.name, "Số & ngày");
        let expected = [
            (1, "1,234,567.89"),
            (2, "15,000₫"),
            (3, "-$12.50"),
            (4, "12.3%"),
            (5, "15/03/2023"),
            (6, "15/03/2023 12:00"),
            (7, "18:00:00"),
            (8, "3.25"),
            (9, "43"),
            (10, "1234"),
        ];
        for (row, text) in expected {
            let cell = sheet.cells.get(&(row, 1)).unwrap();
            assert_eq!(cell.display, text, "hàng {}", row + 1);
        }
        assert!(matches!(
            &sheet.cells.get(&(5, 1)).unwrap().value,
            CellValue::DateTime(_)
        ));
        assert!(matches!(
            &sheet.cells.get(&(1, 1)).unwrap().value,
            CellValue::Number(_)
        ));
    }

    #[test]
    fn merge_freeze_hidden_and_multisheet_workbooks() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/merges_freeze.xlsx");
        let ir = open_bytes(&XlsxHandler, "merges_freeze.xlsx", data).unwrap();
        let DocumentBody::Sheet(doc) = &ir.body else {
            panic!("phải là Sheet");
        };
        assert_eq!(doc.sheets.len(), 2);
        let sheet = &doc.sheets[0];
        assert_eq!(sheet.frozen_rows, 1);
        assert_eq!(sheet.frozen_cols, 1);
        assert_eq!(sheet.row_heights.get(&6), Some(&0.0));
        assert_eq!(sheet.col_widths.get(&2), Some(&0.0));
        assert!(sheet.merges.contains(&office_ir::MergeRange {
            r0: 2,
            c0: 1,
            r1: 3,
            c1: 2
        }));
        let hidden = &doc.sheets[1];
        assert_eq!(hidden.name, "Ẩn");
        assert!(hidden.hidden);
        assert_eq!((hidden.rows, hidden.cols), (2, 1));

        let data = include_bytes!("../../../tests/fixtures/xlsx/multisheet.xlsx");
        let ir = open_bytes(&XlsxHandler, "multisheet.xlsx", data).unwrap();
        let DocumentBody::Sheet(doc) = &ir.body else {
            panic!("phải là Sheet");
        };
        let names: Vec<&str> = doc.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Doanh thu", "Chi phí", "Ghi chú"]);
        let hidden: Vec<bool> = doc.sheets.iter().map(|s| s.hidden).collect();
        assert_eq!(hidden, [false, false, true]);
        assert_eq!((doc.sheets[0].rows, doc.sheets[0].cols), (13, 2));
        assert_eq!(
            doc.sheets[0].cells.get(&(1, 1)).unwrap().display,
            "1,000,000"
        );
        assert_eq!((doc.sheets[1].rows, doc.sheets[1].cols), (4, 2));
    }

    #[test]
    fn dates_1904_datatypes_shared_strings_and_empty_sheets() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/dates_1904.xlsx");
        let ir = open_bytes(&XlsxHandler, "dates_1904.xlsx", data).unwrap();
        let DocumentBody::Sheet(doc) = &ir.body else {
            panic!("phải là Sheet");
        };
        assert!(doc.date1904);
        let sheet = &doc.sheets[0];
        assert_eq!(sheet.cells.get(&(0, 0)).unwrap().display, "01/01/1904");
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "02/01/1904");
        assert_eq!(sheet.cells.get(&(2, 0)).unwrap().display, "01/01/1905");
        assert_eq!(sheet.cells.get(&(3, 0)).unwrap().display, "16/03/2027");
        assert_eq!(
            sheet.cells.get(&(4, 0)).unwrap().display,
            "16/03/2027 12:00"
        );

        let data = include_bytes!("../../../tests/fixtures/xlsx/datatypes.xlsx");
        let ir = open_bytes(&XlsxHandler, "datatypes.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!((sheet.rows, sheet.cols), (6, 5));
        assert_eq!(sheet.cells.get(&(1, 0)).unwrap().display, "TRUE");
        assert!(matches!(
            &sheet.cells.get(&(1, 0)).unwrap().value,
            CellValue::Bool(true)
        ));
        assert_eq!(sheet.cells.get(&(1, 1)).unwrap().display, "FALSE");
        let err = sheet.cells.get(&(1, 2)).unwrap();
        assert!(matches!(&err.value, CellValue::Error(_)));
        assert!(err.display.starts_with('#'), "{}", err.display);
        assert_eq!(sheet.cells.get(&(2, 0)).unwrap().display, "0");
        assert_eq!(sheet.cells.get(&(3, 0)).unwrap().display, "007");
        assert!(matches!(
            &sheet.cells.get(&(3, 1)).unwrap().value,
            CellValue::Text(_)
        ));
        assert_eq!(
            sheet.cells.get(&(4, 0)).unwrap().display,
            "Chuỗi inline <xml> & \"ngoặc\""
        );
        assert!(sheet.cells.get(&(4, 1)).unwrap().style.bold);
        let empty_styled = sheet.cells.get(&(5, 0)).unwrap();
        assert!(matches!(empty_styled.value, CellValue::Empty));
        assert_eq!(empty_styled.style.fill, Some(0xFFF2CC));

        let data = include_bytes!("../../../tests/fixtures/xlsx/shared_strings.xlsx");
        let ir = open_bytes(&XlsxHandler, "shared_strings.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!((sheet.rows, sheet.cols), (10, 1));
        assert_eq!(
            sheet.cells.get(&(0, 0)).unwrap().display,
            "Xin chào Noffice"
        );
        assert!(sheet.cells.get(&(1, 0)).unwrap().display.contains("đ/ơ/ư"));
        assert_eq!(
            sheet.cells.get(&(2, 0)).unwrap().display,
            "Ký tự XML: < > & \" '"
        );
        assert!(sheet.cells.get(&(3, 0)).unwrap().display.contains('😀'));
        assert!(sheet.cells.get(&(4, 0)).unwrap().display.contains('\n'));
        assert_eq!(
            sheet.cells.get(&(5, 0)).unwrap().display,
            "  giữ khoảng trắng đầu cuối  "
        );
        assert_eq!(sheet.cells.get(&(6, 0)).unwrap().display.len(), 500);
        assert!(sheet.cells.get(&(7, 0)).unwrap().display.contains('\t'));
        assert!(sheet.cells.get(&(9, 0)).unwrap().display.contains("ạ ả"));

        let data = include_bytes!("../../../tests/fixtures/xlsx/align_wrap.xlsx");
        let ir = open_bytes(&XlsxHandler, "align_wrap.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        let c00 = sheet.cells.get(&(0, 0)).unwrap();
        assert_eq!(c00.style.h_align, Some(HAlign::Left));
        assert_eq!(c00.style.v_align, Some(VAlign::Top));
        let c11 = sheet.cells.get(&(1, 1)).unwrap();
        assert_eq!(c11.style.h_align, Some(HAlign::Center));
        assert_eq!(c11.style.v_align, Some(VAlign::Center));
        assert!(c11.style.wrap);
        let c22 = sheet.cells.get(&(2, 2)).unwrap();
        assert_eq!(c22.style.h_align, Some(HAlign::Right));
        assert_eq!(c22.style.v_align, Some(VAlign::Bottom));

        let data = include_bytes!("../../../tests/fixtures/xlsx/wide_cols.xlsx");
        let ir = open_bytes(&XlsxHandler, "wide_cols.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!(sheet.col_widths.get(&0), Some(&33.0));
        assert_eq!(sheet.col_widths.get(&1), Some(&299.0));
        assert_eq!(sheet.col_widths.get(&2), Some(&47.0));
        assert_eq!(sheet.row_heights.get(&1), Some(&64.0));
        assert!((sheet.row_heights.get(&3).unwrap() - 85.333).abs() < 0.01);
        assert!(sheet.cells.get(&(2, 1)).unwrap().style.wrap);

        let data = include_bytes!("../../../tests/fixtures/xlsx/empty_sheets.xlsx");
        let ir = open_bytes(&XlsxHandler, "empty_sheets.xlsx", data).unwrap();
        let DocumentBody::Sheet(doc) = &ir.body else {
            panic!("phải là Sheet");
        };
        assert_eq!(doc.sheets.len(), 3);
        assert_eq!((doc.sheets[0].rows, doc.sheets[0].cols), (0, 0));
        let styled = &doc.sheets[1];
        assert_eq!((styled.rows, styled.cols), (3, 3));
        assert!(matches!(
            styled.cells.get(&(0, 0)).unwrap().value,
            CellValue::Empty
        ));
        assert_eq!(
            styled.cells.get(&(2, 2)).unwrap().style.fill,
            Some(0xFFD966)
        );
        let merged = &doc.sheets[2];
        assert_eq!((merged.rows, merged.cols), (2, 2));
        assert_eq!(merged.merges.len(), 1);
        assert!(merged.cells.is_empty());
    }

    #[test]
    fn formula_fixture_keeps_formulas_and_cached_values() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/formulas.xlsx");
        let ir = open_bytes(&XlsxHandler, "formulas.xlsx", data).unwrap();
        assert!(ir.meta.warnings.iter().any(|w| w.code == "formula_cached"));
        let sheet = sheet_of(&ir);
        let sum = sheet.cells.get(&(1, 1)).unwrap();
        assert_eq!(sum.display, "60");
        assert_eq!(sum.formula.as_deref(), Some("=SUM(A2:A4)"));
        let avg = sheet.cells.get(&(2, 1)).unwrap();
        assert_eq!(avg.formula.as_deref(), Some("=AVERAGE(A2:A4)"));
        let text = sheet.cells.get(&(3, 1)).unwrap();
        assert_eq!(text.display, "Đạt");
        assert!(text.formula.as_deref().unwrap().starts_with("=IF("));
        assert!(matches!(&text.value, CellValue::Text(t) if t == "Đạt"));
    }

    #[test]
    fn bad_xlsx_files_report_clear_errors() {
        let corrupted = include_bytes!("../../../tests/fixtures/xlsx/corrupted.xlsx");
        let err = open_bytes(&XlsxHandler, "corrupted.xlsx", corrupted)
            .err()
            .unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");

        let empty = include_bytes!("../../../tests/fixtures/xlsx/empty.xlsx");
        let err = open_bytes(&XlsxHandler, "empty.xlsx", empty).err().unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");

        let truncated = include_bytes!("../../../tests/fixtures/xlsx/truncated.xlsx");
        let err = open_bytes(&XlsxHandler, "truncated.xlsx", truncated)
            .err()
            .unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");

        let encrypted = include_bytes!("../../../tests/fixtures/xlsx/encrypted.xlsx");
        let err = open_bytes(&XlsxHandler, "encrypted.xlsx", encrypted)
            .err()
            .unwrap();
        assert!(matches!(err, OfficeError::Encrypted), "{err:?}");

        // Fixture này chỉ gồm magic OLE + số 0 (header CFB hỏng, không có luồng
        // EncryptedPackage) nên phải báo Corrupted, không phải Encrypted.
        let xls = include_bytes!("../../../tests/fixtures/xlsx/encrypted.xls");
        let err = open_bytes(&XlsHandler, "encrypted.xls", xls).err().unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
    }

    #[test]
    fn single_cell_workbook_and_cell_limit() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/single_cell.xlsx");
        let ir = open_bytes(&XlsxHandler, "single_cell.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!((sheet.rows, sheet.cols), (1, 1));
        assert_eq!(sheet.cells.get(&(0, 0)).unwrap().display, "Xin chào");

        let dir = std::env::temp_dir().join("noffice-xlsx-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("limit_{}.xlsx", std::process::id()));
        std::fs::write(
            &path,
            include_bytes!("../../../tests/fixtures/xlsx/formatting.xlsx"),
        )
        .unwrap();
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let limits = Limits {
            max_cells_per_sheet: 3,
            ..Limits::default()
        };
        let ctx = OpenContext::new(limits, CancellationToken::new());
        let err = XlsxHandler.open(&source, &ctx).err().unwrap();
        assert!(matches!(err, OfficeError::LimitExceeded { .. }), "{err:?}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn far_apart_cells_do_not_allocate_dense_range() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/far_corners.xlsx");
        let ir = open_bytes(&XlsxHandler, "far_corners.xlsx", data).unwrap();
        let sheet = sheet_of(&ir);
        assert_eq!((sheet.rows, sheet.cols), (1_048_576, 16_384));
        assert_eq!(sheet.cells.len(), 2);
    }
}
