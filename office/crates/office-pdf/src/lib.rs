//! Bộ đọc PDF cho Noffice.
//!
//! Crate này cung cấp `PdfHandler` (cắm vào `FormatRegistry` của `office-core`) và
//! engine mặc định `hayro` (cờ `pdf-hayro`, điểm mở rộng E3). Core chỉ làm việc với
//! trait `office_common::PdfEngine` / `PdfDocument`.

use std::sync::Arc;

use office_common::{
    DocSource, FormatHandler, OfficeError, OpenContext, OpenHint, OpenedDocument, PdfEngine,
    ProbeResult,
};
use office_ir::{AssetStore, DocumentBody, DocumentIr, DocumentMeta, PdfRef, SCHEMA_VERSION};

#[cfg(feature = "pdf-hayro")]
mod hayro_engine;

/// Engine mặc định theo cờ Cargo hiện bật.
pub fn default_engine() -> Arc<dyn PdfEngine> {
    #[cfg(feature = "pdf-hayro")]
    {
        Arc::new(hayro_engine::HayroEngine::new())
    }
    #[cfg(not(feature = "pdf-hayro"))]
    {
        Arc::new(UnavailableEngine)
    }
}

/// Engine dự phòng khi không bật cờ engine nào: báo lỗi rõ thay vì panic.
#[cfg(not(feature = "pdf-hayro"))]
struct UnavailableEngine;

#[cfg(not(feature = "pdf-hayro"))]
impl PdfEngine for UnavailableEngine {
    fn id(&self) -> &'static str {
        "unavailable"
    }

    fn open(
        &self,
        _data: Arc<Vec<u8>>,
        _limits: &office_common::Limits,
        _cancel: &office_common::CancellationToken,
    ) -> Result<Box<dyn office_common::PdfDocument>, OfficeError> {
        Err(OfficeError::Unsupported {
            hint: Some("chưa bật engine PDF nào (cờ pdf-hayro)".into()),
        })
    }
}

/// `FormatHandler` cho PDF: kiểm tra magic `%PDF-` / đuôi `.pdf`, mở bằng `PdfEngine`
/// rồi trả `DocumentIr` với `PdfRef` (kích thước từng trang) kèm backend render.
pub struct PdfHandler {
    engine: Arc<dyn PdfEngine>,
}

impl Default for PdfHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfHandler {
    pub fn new() -> Self {
        Self {
            engine: default_engine(),
        }
    }

    /// Cho phép cắm engine khác qua trait `PdfEngine` (dùng trong test và tương lai pdfium).
    pub fn with_engine(engine: Arc<dyn PdfEngine>) -> Self {
        Self { engine }
    }

    pub fn engine_id(&self) -> &'static str {
        self.engine.id()
    }

    fn load(&self, source: &DocSource, ctx: &OpenContext) -> Result<OpenedDocument, OfficeError> {
        ctx.cancel.check()?;
        let bytes = source.read_all_limited(ctx.limits.max_file_bytes)?;
        if bytes.is_empty() {
            return Err(OfficeError::corrupted("tệp PDF rỗng"));
        }
        let document = self
            .engine
            .open(Arc::new(bytes), &ctx.limits, &ctx.cancel)?;
        let count = document.page_count();
        if count == 0 {
            return Err(OfficeError::corrupted("PDF không có trang nào"));
        }
        if count > ctx.limits.max_pages {
            return Err(OfficeError::limit(format!(
                "PDF có {count} trang, vượt giới hạn {}",
                ctx.limits.max_pages
            )));
        }
        let pages = document.page_sizes().to_vec();
        let meta = DocumentMeta {
            source_format: "pdf".to_string(),
            page_count: Some(count),
            ..Default::default()
        };
        let ir = DocumentIr {
            schema_version: SCHEMA_VERSION,
            meta,
            body: DocumentBody::Pdf(PdfRef { pages }),
            assets: AssetStore::default(),
        };
        Ok(OpenedDocument {
            ir,
            pdf: Some(document),
        })
    }
}

impl FormatHandler for PdfHandler {
    fn id(&self) -> &'static str {
        "pdf"
    }

    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult {
        let has_magic = source
            .read_head(1024)
            .map(|head| contains(&head, b"%PDF-"))
            .unwrap_or(false);
        if has_magic {
            return ProbeResult::Strong;
        }
        if hint.ext_is(&["pdf"]) {
            // Có đuôi .pdf: giao cho PDF xử lý để báo lỗi hỏng rõ ràng thay vì "chưa hỗ trợ".
            return ProbeResult::Strong;
        }
        ProbeResult::NoMatch
    }

    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError> {
        Ok(self.load(source, ctx)?.ir)
    }

    fn open_document(
        &self,
        source: &DocSource,
        ctx: &OpenContext,
    ) -> Result<OpenedDocument, OfficeError> {
        self.load(source, ctx)
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use office_common::{CancellationToken, Limits, PdfDocument};
    use std::io::Write;

    fn temp_copy(name: &str, data: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("noffice-pdf-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{}_{}_{}", std::process::id(), name, unique()));
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(data).unwrap();
        path
    }

    fn unique() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }

    fn ctx() -> OpenContext {
        OpenContext::new(Limits::default(), CancellationToken::new())
    }

    #[cfg(feature = "pdf-hayro")]
    #[test]
    fn opens_minimal_pdf_and_renders_page() {
        let data = include_bytes!("../../../tests/fixtures/pdf/minimal.pdf");
        let path = temp_copy("minimal.pdf", data);
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        assert_eq!(handler.engine_id(), "hayro");
        let opened = handler.open_document(&source, &ctx()).unwrap();
        assert_eq!(opened.ir.meta.source_format, "pdf");
        assert_eq!(opened.ir.meta.page_count, Some(1));
        let DocumentBody::Pdf(pdf_ref) = &opened.ir.body else {
            panic!("phải là PdfRef");
        };
        assert_eq!(pdf_ref.pages.len(), 1);
        assert!((pdf_ref.pages[0].w_pt - 612.0).abs() < 1.0);
        assert!((pdf_ref.pages[0].h_pt - 792.0).abs() < 1.0);
        let doc = opened.pdf.expect("phải có PdfDocument");
        let cancel = CancellationToken::new();
        let bitmap = doc.render_page(0, 300, 0, &cancel).unwrap();
        assert!(
            bitmap.width >= 290 && bitmap.width <= 310,
            "w={}",
            bitmap.width
        );
        assert!(
            bitmap.height >= 370 && bitmap.height <= 400,
            "h={}",
            bitmap.height
        );
        assert_eq!(
            bitmap.rgba.len(),
            (bitmap.width * bitmap.height * 4) as usize
        );
        // Trang có nền trắng và chữ đen: phải có cả hai loại pixel.
        let mut dark = 0usize;
        let mut light = 0usize;
        for px in bitmap.rgba.as_chunks::<4>().0 {
            let lum = px[0] as u32 + px[1] as u32 + px[2] as u32;
            if lum < 200 {
                dark += 1;
            }
            if lum > 700 {
                light += 1;
            }
        }
        assert!(dark > 50, "phải vẽ được chữ (dark={dark})");
        assert!(light > 1000, "phải có nền trắng (light={light})");
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "pdf-hayro")]
    #[test]
    fn multipage_reports_each_page_size() {
        let data = include_bytes!("../../../tests/fixtures/pdf/multipage.pdf");
        let path = temp_copy("multipage.pdf", data);
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        let opened = handler.open_document(&source, &ctx()).unwrap();
        let pdf_ref = match &opened.ir.body {
            DocumentBody::Pdf(p) => p,
            _ => panic!("phải là PdfRef"),
        };
        assert_eq!(pdf_ref.pages.len(), 3);
        assert!((pdf_ref.pages[0].w_pt - 612.0).abs() < 1.0);
        assert!((pdf_ref.pages[1].w_pt - 792.0).abs() < 1.0);
        assert!((pdf_ref.pages[1].h_pt - 612.0).abs() < 1.0);
        assert!((pdf_ref.pages[2].w_pt - 300.0).abs() < 1.0);
        let doc = opened.pdf.unwrap();
        let cancel = CancellationToken::new();
        for page in 0..3 {
            let bitmap = doc.render_page(page, 200, 0, &cancel).unwrap();
            assert!(bitmap.width > 0 && bitmap.height > 0);
        }
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "pdf-hayro")]
    #[test]
    fn corrupted_pdf_reports_clear_error() {
        let path = temp_copy("corrupted.pdf", b"this is not a pdf file\n");
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        let err = handler.open_document(&source, &ctx()).err().unwrap();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "pdf-hayro")]
    #[test]
    fn truncated_pdf_does_not_panic() {
        let data = include_bytes!("../../../tests/fixtures/pdf/truncated.pdf");
        let path = temp_copy("truncated.pdf", data);
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        // Hoặc mở được (có cảnh báo hayro) hoặc báo lỗi hỏng — miễn không panic.
        match handler.open_document(&source, &ctx()) {
            Ok(opened) => {
                if let Some(doc) = opened.pdf {
                    let cancel = CancellationToken::new();
                    let _ = doc.render_page(0, 200, 0, &cancel);
                }
            }
            Err(e) => assert!(matches!(e, OfficeError::Corrupted { .. })),
        }
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "pdf-hayro")]
    #[test]
    fn encrypted_pdf_reports_encrypted() {
        let data = include_bytes!("../../../tests/fixtures/pdf/encrypted.pdf");
        let path = temp_copy("encrypted.pdf", data);
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        let err = handler.open_document(&source, &ctx()).err().unwrap();
        assert!(matches!(err, OfficeError::Encrypted), "{err:?}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn probe_uses_magic_then_extension() {
        let path = temp_copy("magic.bin", b"%PDF-1.4\n");
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::new();
        assert_eq!(
            handler.probe(&source, &OpenHint::from_name("no-ext")),
            ProbeResult::Strong
        );
        let _ = std::fs::remove_file(path);
    }

    struct FakeEngine;

    struct FakeDocument {
        pages: [office_ir::PageSize; 1],
    }

    impl PdfDocument for FakeDocument {
        fn engine_id(&self) -> &'static str {
            "fake"
        }
        fn page_count(&self) -> u32 {
            1
        }
        fn page_sizes(&self) -> &[office_ir::PageSize] {
            &self.pages
        }
        fn render_page(
            &self,
            _page: u32,
            width_px: u32,
            _height_px: u32,
            _cancel: &CancellationToken,
        ) -> Result<office_common::Bitmap, OfficeError> {
            Ok(office_common::Bitmap {
                width: width_px,
                height: 1,
                rgba: vec![0; width_px as usize * 4],
            })
        }
    }

    impl PdfEngine for FakeEngine {
        fn id(&self) -> &'static str {
            "fake"
        }
        fn open(
            &self,
            _data: Arc<Vec<u8>>,
            _limits: &Limits,
            _cancel: &CancellationToken,
        ) -> Result<Box<dyn PdfDocument>, OfficeError> {
            Ok(Box::new(FakeDocument {
                pages: [office_ir::PageSize {
                    w_pt: 200.0,
                    h_pt: 100.0,
                }],
            }))
        }
    }

    /// Điểm mở rộng E3: PdfHandler dùng được engine bất kỳ cùng trait PdfEngine.
    #[test]
    fn handler_accepts_alternate_engine() {
        let path = temp_copy("fake.pdf", b"%PDF-1.4\nanything");
        let source = DocSource::new(&path, &Limits::default()).unwrap();
        let handler = PdfHandler::with_engine(Arc::new(FakeEngine));
        assert_eq!(handler.engine_id(), "fake");
        let opened = handler.open_document(&source, &ctx()).unwrap();
        let doc = opened.pdf.unwrap();
        assert_eq!(doc.engine_id(), "fake");
        assert_eq!(doc.page_sizes()[0].w_pt, 200.0);
        let _ = std::fs::remove_file(path);
    }
}
