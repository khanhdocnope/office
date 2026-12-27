//! Lõi điều phối của Noffice.
//!
//! `Engine` là facade duy nhất mà vỏ Android (qua FFI) và `office-cli` sử dụng:
//! mở tài liệu (qua `FormatRegistry`), giữ `Session`, render trang, sinh HTML,
//! trả viewport bảng tính và tài nguyên ảnh.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use office_common::{
    Bitmap, CancellationToken, DocSource, FormatHandler, Limits, OfficeError, OpenContext,
    OpenHint, OpenedDocument, PdfDocument, ProbeResult,
};
use office_ir::{DocumentBody, DocumentIr, DocumentKind, Sheet};
use office_render::render_flow_html;
use serde::Serialize;

pub mod cache;
pub mod sheet_view;

use cache::{BitmapCache, CacheKey};

const API_VERSION: u32 = 1;

/// Phiên bản giao thức giữa vỏ UI và lõi.
pub fn api_version() -> u32 {
    API_VERSION
}

// ---------------------------------------------------------------------------
// Registry định dạng
// ---------------------------------------------------------------------------

/// Thứ tự đăng ký handler. Các giai đoạn sau thêm handler vào đây (cùng cờ Cargo).
pub struct FormatRegistry {
    handlers: Vec<Box<dyn FormatHandler>>,
}

impl FormatRegistry {
    pub fn with_defaults() -> Self {
        let mut handlers: Vec<Box<dyn FormatHandler>> = Vec::new();
        #[cfg(feature = "format-pdf")]
        handlers.push(Box::new(office_pdf::PdfHandler::new()));
        #[cfg(feature = "format-docx")]
        {
            handlers.push(Box::new(office_docx::DocxHandler));
            handlers.push(Box::new(office_docx::DocHandler));
            handlers.push(Box::new(office_docx::RtfHandler));
            handlers.push(Box::new(office_docx::OdtHandler));
        }
        #[cfg(feature = "format-sheet")]
        {
            handlers.push(Box::new(office_xlsx::XlsxHandler));
            handlers.push(Box::new(office_xlsx::XlsHandler));
            handlers.push(Box::new(office_xlsx::XlsbHandler));
            handlers.push(Box::new(office_xlsx::OdsHandler));
            handlers.push(Box::new(office_xlsx::CsvHandler));
        }
        handlers.push(Box::new(office_txt::MarkdownHandler));
        handlers.push(Box::new(office_txt::TxtHandler));
        Self { handlers }
    }

    pub fn handler_ids(&self) -> Vec<&'static str> {
        self.handlers.iter().map(|h| h.id()).collect()
    }

    pub fn open(
        &self,
        source: &DocSource,
        hint: &OpenHint,
        ctx: &OpenContext,
    ) -> Result<OpenedDocument, OfficeError> {
        let mut weak: Option<&dyn FormatHandler> = None;
        for handler in &self.handlers {
            match handler.probe(source, hint) {
                ProbeResult::Strong => match handler.open_document(source, ctx) {
                    Ok(opened) => return Ok(opened),
                    Err(OfficeError::Unsupported { .. }) => continue,
                    Err(e) => return Err(e),
                },
                ProbeResult::Weak => {
                    if weak.is_none() {
                        weak = Some(handler.as_ref());
                    }
                }
                ProbeResult::NoMatch => {}
            }
        }
        if let Some(handler) = weak {
            match handler.open_document(source, ctx) {
                Ok(opened) => return Ok(opened),
                Err(OfficeError::Unsupported { .. }) => {}
                Err(e) => return Err(e),
            }
        }
        Err(OfficeError::Unsupported {
            hint: hint.ext.clone(),
        })
    }
}

// ---------------------------------------------------------------------------
// DTO thông tin tài liệu (chuyển cho UI dưới dạng JSON)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageDto {
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetInfo {
    pub name: String,
    pub hidden: bool,
    pub rows: u32,
    pub cols: u32,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DocumentInfo {
    pub kind: String,
    pub format: String,
    pub title: String,
    pub pages: Vec<PageDto>,
    pub slide_count: u32,
    pub slide_width_pt: f32,
    pub slide_height_pt: f32,
    pub sheets: Vec<SheetInfo>,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

pub struct Session {
    pub ir: DocumentIr,
    pub title: String,
    pub limits: Limits,
    pub cancel: CancellationToken,
    flow_html: Mutex<Option<String>>,
    pdf: Option<Box<dyn PdfDocument>>,
    cache: Mutex<BitmapCache>,
}

impl Session {
    fn info(&self) -> DocumentInfo {
        let mut info = DocumentInfo {
            kind: self.ir.kind().as_str().to_string(),
            format: self.ir.meta.source_format.clone(),
            title: self.title.clone(),
            warnings: self
                .ir
                .meta
                .warnings
                .iter()
                .map(|w| w.message.clone())
                .collect(),
            ..Default::default()
        };
        match &self.ir.body {
            DocumentBody::Flow(_) => {}
            DocumentBody::Paged(paged) => {
                info.slide_count = paged.slides.len() as u32;
                info.slide_width_pt = paged.width_pt;
                info.slide_height_pt = paged.height_pt;
                info.notes = paged
                    .slides
                    .iter()
                    .map(|s| s.notes.clone().unwrap_or_default())
                    .collect();
            }
            DocumentBody::Sheet(doc) => {
                info.sheets = doc
                    .sheets
                    .iter()
                    .map(|s| SheetInfo {
                        name: s.name.clone(),
                        hidden: s.hidden,
                        rows: s.rows,
                        cols: s.cols,
                    })
                    .collect();
            }
            DocumentBody::Pdf(pdf) => {
                info.pages = pdf
                    .pages
                    .iter()
                    .map(|p| PageDto {
                        w: p.w_pt,
                        h: p.h_pt,
                    })
                    .collect();
            }
        }
        info
    }

    pub fn flow_html(&self) -> Result<String, OfficeError> {
        let mut guard = self
            .flow_html
            .lock()
            .map_err(|_| OfficeError::Internal("khóa flow_html bị hỏng".into()))?;
        if let Some(html) = guard.as_ref() {
            return Ok(html.clone());
        }
        match &self.ir.body {
            DocumentBody::Flow(_) => {
                let html = render_flow_html(&self.ir, &self.title);
                *guard = Some(html.clone());
                Ok(html)
            }
            _ => Err(OfficeError::Unsupported {
                hint: Some("flow_html chỉ dành cho tài liệu dạng dòng chảy".into()),
            }),
        }
    }

    pub fn render_page(
        &self,
        page: u32,
        width_px: u32,
        height_px: u32,
    ) -> Result<Bitmap, OfficeError> {
        self.cancel.check()?;
        let Some(pdf) = self.pdf.as_deref() else {
            return Err(OfficeError::Unsupported {
                hint: Some(format!(
                    "chưa hỗ trợ render trang cho loại {}",
                    self.ir.kind().as_str()
                )),
            });
        };
        let count = pdf.page_count();
        if page >= count {
            return Err(OfficeError::corrupted(format!(
                "không có trang {page} (tài liệu có {count} trang)"
            )));
        }
        let key = CacheKey::new(page, width_px, height_px);
        {
            let mut cache = self
                .cache
                .lock()
                .map_err(|_| OfficeError::Internal("khóa cache bị hỏng".into()))?;
            if let Some(bitmap) = cache.get(key) {
                return Ok(bitmap);
            }
        }
        let bitmap = pdf.render_page(page, width_px, height_px, &self.cancel)?;
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(key, bitmap.clone());
        }
        Ok(bitmap)
    }

    pub fn sheet(&self, sheet: u32) -> Result<&Sheet, OfficeError> {
        match &self.ir.body {
            DocumentBody::Sheet(doc) => doc
                .sheets
                .get(sheet as usize)
                .ok_or_else(|| OfficeError::corrupted(format!("không có trang tính {sheet}"))),
            _ => Err(OfficeError::Unsupported {
                hint: Some("tài liệu không phải bảng tính".into()),
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub struct Engine {
    registry: FormatRegistry,
    limits: Limits,
    sessions: Mutex<HashMap<u64, Arc<Session>>>,
    next_id: AtomicU64,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

impl Engine {
    pub fn new(limits: Limits) -> Self {
        Self {
            registry: FormatRegistry::with_defaults(),
            limits,
            sessions: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        }
    }

    pub fn handler_ids(&self) -> Vec<&'static str> {
        self.registry.handler_ids()
    }

    pub fn open(&self, path: &str, display_name: &str) -> Result<(u64, DocumentInfo), OfficeError> {
        self.open_with_password(path, display_name, None)
    }

    pub fn open_with_password(
        &self,
        path: &str,
        display_name: &str,
        password: Option<String>,
    ) -> Result<(u64, DocumentInfo), OfficeError> {
        let source = DocSource::new(path, &self.limits)?;
        let hint = OpenHint::from_name(if display_name.is_empty() {
            path
        } else {
            display_name
        });
        let ctx = OpenContext::with_password(
            self.limits.clone(),
            CancellationToken::new(),
            password,
        );
        let opened = self.registry.open(&source, &hint, &ctx)?;
        let ir = opened.ir;
        let title = ir
            .meta
            .title
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                let base = if display_name.is_empty() {
                    path
                } else {
                    display_name
                };
                base.rsplit('/').next().unwrap_or(base).to_string()
            });
        let session = Arc::new(Session {
            ir,
            title,
            limits: self.limits.clone(),
            cancel: CancellationToken::new(),
            flow_html: Mutex::new(None),
            pdf: opened.pdf,
            cache: Mutex::new(BitmapCache::new(self.limits.cache_bytes)),
        });
        let info = session.info();
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        self.sessions
            .lock()
            .map_err(|_| OfficeError::Internal("khóa sessions bị hỏng".into()))?
            .insert(id, session);
        Ok((id, info))
    }

    pub fn session(&self, handle: u64) -> Result<Arc<Session>, OfficeError> {
        self.sessions
            .lock()
            .map_err(|_| OfficeError::Internal("khóa sessions bị hỏng".into()))?
            .get(&handle)
            .cloned()
            .ok_or_else(|| OfficeError::Internal(format!("handle {handle} không hợp lệ")))
    }

    pub fn close(&self, handle: u64) {
        if let Ok(mut map) = self.sessions.lock() {
            if let Some(session) = map.remove(&handle) {
                session.cancel.cancel();
            }
        }
    }

    pub fn close_all(&self) {
        if let Ok(mut map) = self.sessions.lock() {
            for (_, session) in map.drain() {
                session.cancel.cancel();
            }
        }
    }

    pub fn render_page(
        &self,
        handle: u64,
        page: u32,
        width_px: u32,
        height_px: u32,
    ) -> Result<Bitmap, OfficeError> {
        let session = self.session(handle)?;
        let max = session.limits.max_render_dim;
        let w = width_px.clamp(16, max);
        let h = if height_px == 0 {
            0
        } else {
            height_px.clamp(16, max)
        };
        session.render_page(page, w, h)
    }

    pub fn flow_html(&self, handle: u64) -> Result<String, OfficeError> {
        self.session(handle)?.flow_html()
    }

    pub fn asset(&self, handle: u64, asset_id: u32) -> Result<(String, Vec<u8>), OfficeError> {
        let session = self.session(handle)?;
        let asset = session
            .ir
            .assets
            .get(asset_id)
            .ok_or_else(|| OfficeError::corrupted(format!("không có tài nguyên {asset_id}")))?;
        Ok((asset.mime.clone(), asset.data.clone()))
    }

    pub fn viewport(
        &self,
        handle: u64,
        sheet: u32,
        r0: u32,
        r1: u32,
        c0: u32,
        c1: u32,
    ) -> Result<sheet_view::ViewportDto, OfficeError> {
        let session = self.session(handle)?;
        let sheet = session.sheet(sheet)?;
        Ok(sheet_view::viewport(sheet, r0, r1, c0, c1))
    }
}

/// Tiện ích: mô tả loại tài liệu từ IR.
pub fn kind_of(ir: &DocumentIr) -> DocumentKind {
    ir.kind()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_file(name: &str, content: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("noffice-core-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!(
            "{}_{}_{}",
            std::process::id(),
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(content).unwrap();
        path
    }

    #[test]
    fn opens_txt_as_flow_and_renders_html() {
        let path = temp_file("sample.txt", "Xin chào Noffice\nDòng hai".as_bytes());
        let engine = Engine::default();
        let (handle, info) = engine.open(path.to_str().unwrap(), "sample.txt").unwrap();
        assert_eq!(info.kind, "flow");
        assert_eq!(info.format, "txt");
        assert_eq!(info.title, "sample.txt");
        let html = engine.flow_html(handle).unwrap();
        assert!(html.contains("Xin chào Noffice"));
        assert!(html.contains("Dòng hai"));
        // Tài liệu Flow không render trang bitmap.
        assert!(matches!(
            engine.render_page(handle, 0, 100, 0),
            Err(OfficeError::Unsupported { .. })
        ));
        assert!(matches!(
            engine.viewport(handle, 0, 0, 5, 0, 5),
            Err(OfficeError::Unsupported { .. })
        ));
        engine.close(handle);
        assert!(engine.session(handle).is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn unsupported_binary_is_rejected() {
        let path = temp_file("blob.bin", &[0u8, 1, 2, 3, 0, 0, 255, 254, 0, 9]);
        let engine = Engine::default();
        let err = engine.open(path.to_str().unwrap(), "blob.bin").unwrap_err();
        assert!(matches!(err, OfficeError::Unsupported { .. }));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn registry_lists_txt_and_markdown() {
        let engine = Engine::default();
        let ids = engine.handler_ids();
        assert!(ids.contains(&"txt"));
        assert!(ids.contains(&"markdown"));
        #[cfg(feature = "format-pdf")]
        assert!(ids.contains(&"pdf"));
        #[cfg(feature = "format-docx")]
        {
            assert!(ids.contains(&"docx"));
            assert!(ids.contains(&"doc"));
            assert!(ids.contains(&"rtf"));
            assert!(ids.contains(&"odt"));
        }
        #[cfg(feature = "format-sheet")]
        {
            assert!(ids.contains(&"xlsx"));
            assert!(ids.contains(&"xls"));
            assert!(ids.contains(&"xlsb"));
            assert!(ids.contains(&"ods"));
            assert!(ids.contains(&"csv"));
        }
    }

    struct FakePdfDoc {
        pages: Vec<office_ir::PageSize>,
        renders: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl PdfDocument for FakePdfDoc {
        fn engine_id(&self) -> &'static str {
            "fake"
        }

        fn page_count(&self) -> u32 {
            self.pages.len() as u32
        }

        fn page_sizes(&self) -> &[office_ir::PageSize] {
            &self.pages
        }

        fn render_page(
            &self,
            page: u32,
            width_px: u32,
            _height_px: u32,
            _cancel: &CancellationToken,
        ) -> Result<Bitmap, OfficeError> {
            self.renders
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let fill = (page as u8).wrapping_add(1);
            Ok(Bitmap {
                width: width_px.min(4),
                height: 2,
                rgba: vec![fill; 32],
            })
        }
    }

    /// Điểm mở rộng E3: Session chỉ phụ thuộc trait PdfDocument, thay engine giả được
    /// và cache bitmap LRU phục vụ lần render thứ hai mà không gọi engine.
    #[test]
    fn session_renders_with_fake_pdf_document_and_caches() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let page = office_ir::PageSize {
            w_pt: 100.0,
            h_pt: 200.0,
        };
        let renders = Arc::new(AtomicUsize::new(0));
        let fake = FakePdfDoc {
            pages: vec![page],
            renders: Arc::clone(&renders),
        };
        let ir = DocumentIr {
            schema_version: office_ir::SCHEMA_VERSION,
            meta: office_ir::DocumentMeta {
                source_format: "pdf".into(),
                ..Default::default()
            },
            body: DocumentBody::Pdf(office_ir::PdfRef { pages: vec![page] }),
            assets: office_ir::AssetStore::default(),
        };
        let session = Session {
            ir,
            title: "fake.pdf".into(),
            limits: Limits::default(),
            cancel: CancellationToken::new(),
            flow_html: Mutex::new(None),
            pdf: Some(Box::new(fake)),
            cache: Mutex::new(BitmapCache::new(1024)),
        };
        let first = session.render_page(0, 4, 0).unwrap();
        let second = session.render_page(0, 4, 0).unwrap();
        assert_eq!(first.width, 4);
        assert_eq!(first.rgba, second.rgba);
        assert_eq!(
            renders.load(Ordering::SeqCst),
            1,
            "lần hai phải lấy từ cache"
        );
        assert_eq!(session.cache.lock().unwrap().len(), 1);
        assert!(session.render_page(1, 4, 0).is_err());
    }

    #[cfg(feature = "format-pdf")]
    #[test]
    fn opens_pdf_renders_and_rejects_page_out_of_range() {
        let data = include_bytes!("../../../tests/fixtures/pdf/minimal.pdf");
        let path = temp_file("minimal.pdf", data);
        let engine = Engine::default();
        let (handle, info) = engine.open(path.to_str().unwrap(), "minimal.pdf").unwrap();
        assert_eq!(info.kind, "pdf");
        assert_eq!(info.format, "pdf");
        assert_eq!(info.pages.len(), 1);
        assert!((info.pages[0].w - 612.0).abs() < 1.0);
        assert!((info.pages[0].h - 792.0).abs() < 1.0);
        let bitmap = engine.render_page(handle, 0, 120, 0).unwrap();
        assert!(bitmap.width >= 115 && bitmap.width <= 125);
        assert!(bitmap.height > bitmap.width, "trang dọc");
        assert!(matches!(
            engine.render_page(handle, 1, 120, 0),
            Err(OfficeError::Corrupted { .. })
        ));
        // Cache: gọi lại cùng kích thước vẫn trả cùng bitmap.
        let again = engine.render_page(handle, 0, 120, 0).unwrap();
        assert_eq!(bitmap.rgba, again.rgba);
        engine.close(handle);
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "format-pdf")]
    #[test]
    fn pdf_extension_with_garbage_is_corrupted_not_unsupported() {
        let path = temp_file("garbage.pdf", b"not a pdf at all");
        let engine = Engine::default();
        let err = engine
            .open(path.to_str().unwrap(), "garbage.pdf")
            .unwrap_err();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "format-sheet")]
    #[test]
    fn opens_csv_as_sheet_and_returns_viewport() {
        let path = temp_file("sample.csv", "Tên;Giá\nBàn;120000\nGhế;0,5\n".as_bytes());
        let engine = Engine::default();
        let (handle, info) = engine.open(path.to_str().unwrap(), "sample.csv").unwrap();
        assert_eq!(info.kind, "sheet");
        assert_eq!(info.format, "csv");
        assert_eq!(info.sheets.len(), 1);
        assert_eq!(info.sheets[0].rows, 3);
        assert_eq!(info.sheets[0].cols, 2);
        let vp = engine.viewport(handle, 0, 0, 10, 0, 10).unwrap();
        assert_eq!(vp.total_rows, 3);
        assert_eq!(vp.total_cols, 2);
        let c00 = vp.cells.iter().find(|c| c.r == 0 && c.c == 0).unwrap();
        assert_eq!(c00.text, "Tên");
        let c11 = vp.cells.iter().find(|c| c.r == 1 && c.c == 1).unwrap();
        assert_eq!(c11.text, "120000");
        // Sheet không render trang bitmap.
        assert!(matches!(
            engine.render_page(handle, 0, 100, 0),
            Err(OfficeError::Unsupported { .. })
        ));
        engine.close(handle);
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "format-sheet")]
    #[test]
    fn opens_xlsx_fixture_with_styles_and_merges() {
        let data = include_bytes!("../../../tests/fixtures/xlsx/formatting.xlsx");
        let path = temp_file("formatting.xlsx", data);
        let engine = Engine::default();
        let (handle, info) = engine
            .open(path.to_str().unwrap(), "formatting.xlsx")
            .unwrap();
        assert_eq!(info.kind, "sheet");
        assert_eq!(info.format, "xlsx");
        assert!(!info.sheets.is_empty());
        assert_eq!(info.sheets[0].rows, 6);
        let vp = engine.viewport(handle, 0, 0, 10, 0, 10).unwrap();
        let title = vp.cells.iter().find(|c| c.r == 0 && c.c == 0).unwrap();
        assert_eq!(title.text, "Báo cáo bán hàng");
        assert!(title.bold);
        assert_eq!(title.cs, 3);
        assert_eq!(title.ha, "center");
        let num = vp.cells.iter().find(|c| c.r == 2 && c.c == 1).unwrap();
        assert_eq!(num.text, "120,000₫");
        engine.close(handle);
        let _ = std::fs::remove_file(path);
    }

    #[cfg(feature = "format-sheet")]
    #[test]
    fn encrypted_or_corrupted_xlsx_reports_error() {
        let path = temp_file(
            "enc.xlsx",
            &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1],
        );
        let engine = Engine::default();
        let err = engine.open(path.to_str().unwrap(), "enc.xlsx").unwrap_err();
        assert!(matches!(err, OfficeError::Encrypted), "{err:?}");
        let _ = std::fs::remove_file(path);
        let bad = temp_file("bad.xlsx", b"not a zip at all");
        let err = engine.open(bad.to_str().unwrap(), "bad.xlsx").unwrap_err();
        assert!(matches!(err, OfficeError::Corrupted { .. }), "{err:?}");
        let _ = std::fs::remove_file(bad);
    }
}
