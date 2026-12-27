//! Kiểu dùng chung giữa các crate của Noffice: lỗi, giới hạn an toàn, nguồn tài liệu,
//! truy cập zip/XML có giới hạn, và trait `FormatHandler`.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use office_ir::{DocumentIr, PageSize};
use roxmltree::{Document, Node, ParsingOptions};
use zip::ZipArchive;

pub mod cfb;

// ---------------------------------------------------------------------------
// Lỗi
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, thiserror::Error)]
pub enum OfficeError {
    #[error("định dạng chưa được hỗ trợ")]
    Unsupported { hint: Option<String> },
    #[error("tệp được bảo vệ bằng mật khẩu")]
    Encrypted,
    #[error("tệp bị hỏng: {detail}")]
    Corrupted { detail: String },
    #[error("vượt giới hạn an toàn: {what}")]
    LimitExceeded { what: String },
    #[error("đã hủy")]
    Cancelled,
    #[error("lỗi vào/ra: {0}")]
    Io(String),
    #[error("lỗi nội bộ: {0}")]
    Internal(String),
}

impl OfficeError {
    /// Mã lỗi ổn định để chuyển qua biên FFI/UI.
    pub fn kind(&self) -> &'static str {
        match self {
            OfficeError::Unsupported { .. } => "unsupported",
            OfficeError::Encrypted => "encrypted",
            OfficeError::Corrupted { .. } => "corrupted",
            OfficeError::LimitExceeded { .. } => "limit",
            OfficeError::Cancelled => "cancelled",
            OfficeError::Io(_) => "io",
            OfficeError::Internal(_) => "internal",
        }
    }

    pub fn corrupted(detail: impl Into<String>) -> Self {
        OfficeError::Corrupted {
            detail: detail.into(),
        }
    }

    pub fn limit(what: impl Into<String>) -> Self {
        OfficeError::LimitExceeded { what: what.into() }
    }
}

impl From<std::io::Error> for OfficeError {
    fn from(e: std::io::Error) -> Self {
        OfficeError::Io(e.to_string())
    }
}

// ---------------------------------------------------------------------------
// Hủy tác vụ
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    pub fn check(&self) -> Result<(), OfficeError> {
        if self.is_cancelled() {
            Err(OfficeError::Cancelled)
        } else {
            Ok(())
        }
    }
}

// ---------------------------------------------------------------------------
// Giới hạn an toàn
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Limits {
    pub max_file_bytes: u64,
    pub max_uncompressed_bytes: u64,
    pub max_zip_entries: usize,
    pub max_entry_bytes: u64,
    pub max_compression_ratio: u64,
    pub max_xml_bytes: u64,
    pub xml_nodes_limit: u32,
    pub max_text_bytes: u64,
    pub max_asset_bytes_total: u64,
    pub max_image_pixels: u64,
    pub max_pages: u32,
    pub max_slides: u32,
    pub max_sheets: u32,
    pub max_cells_per_sheet: u64,
    pub max_shapes_per_slide: u32,
    pub max_render_dim: u32,
    pub cache_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: 300 * 1024 * 1024,
            max_uncompressed_bytes: 1024 * 1024 * 1024,
            max_zip_entries: 10_000,
            max_entry_bytes: 256 * 1024 * 1024,
            max_compression_ratio: 200,
            max_xml_bytes: 64 * 1024 * 1024,
            xml_nodes_limit: 3_000_000,
            max_text_bytes: 64 * 1024 * 1024,
            max_asset_bytes_total: 512 * 1024 * 1024,
            max_image_pixels: 50_000_000,
            max_pages: 10_000,
            max_slides: 2_000,
            max_sheets: 200,
            max_cells_per_sheet: 5_000_000,
            max_shapes_per_slide: 5_000,
            max_render_dim: 4096,
            cache_bytes: 96 * 1024 * 1024,
        }
    }
}

// ---------------------------------------------------------------------------
// Bitmap
// ---------------------------------------------------------------------------

/// Ảnh RGBA8 không nhân trước (straight alpha), hàng trước.
#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// Đóng gói cho FFI: 4 byte width (LE) + 4 byte height (LE) + RGBA.
    pub fn to_wire(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + self.rgba.len());
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
        out.extend_from_slice(&self.rgba);
        out
    }
}

// ---------------------------------------------------------------------------
// Nguồn tài liệu
// ---------------------------------------------------------------------------

/// Nguồn tài liệu: hiện là đường dẫn tới bản sao trong bộ nhớ đệm của app.
#[derive(Debug, Clone)]
pub struct DocSource {
    path: PathBuf,
    len: u64,
}

impl DocSource {
    pub fn new(path: impl Into<PathBuf>, limits: &Limits) -> Result<Self, OfficeError> {
        let path = path.into();
        let md = std::fs::metadata(&path)?;
        if !md.is_file() {
            return Err(OfficeError::Io("không phải tệp thường".into()));
        }
        if md.len() > limits.max_file_bytes {
            return Err(OfficeError::limit(format!(
                "tệp {} byte vượt mức tối đa {} byte",
                md.len(),
                limits.max_file_bytes
            )));
        }
        Ok(Self {
            path,
            len: md.len(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn open(&self) -> Result<File, OfficeError> {
        Ok(File::open(&self.path)?)
    }

    pub fn read_head(&self, n: usize) -> Result<Vec<u8>, OfficeError> {
        let mut file = self.open()?;
        let mut buf = vec![0u8; n.min(1024 * 1024)];
        let mut filled = 0;
        while filled < buf.len() {
            let read = file.read(&mut buf[filled..])?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        buf.truncate(filled);
        Ok(buf)
    }

    pub fn read_all_limited(&self, max_bytes: u64) -> Result<Vec<u8>, OfficeError> {
        if self.len > max_bytes {
            return Err(OfficeError::limit(format!(
                "tệp {} byte vượt mức {} byte",
                self.len, max_bytes
            )));
        }
        Ok(std::fs::read(&self.path)?)
    }
}

// ---------------------------------------------------------------------------
// Trait handler định dạng
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct OpenHint {
    pub file_name: Option<String>,
    pub ext: Option<String>,
}

impl OpenHint {
    pub fn from_name(name: &str) -> Self {
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        Self {
            file_name: Some(name.to_string()),
            ext,
        }
    }

    pub fn ext_is(&self, exts: &[&str]) -> bool {
        match &self.ext {
            Some(ext) => exts.iter().any(|e| e == ext),
            None => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeResult {
    NoMatch,
    Weak,
    Strong,
}

pub struct OpenContext {
    pub limits: Limits,
    pub cancel: CancellationToken,
    pub password: Option<String>,
}

impl OpenContext {
    pub fn new(limits: Limits, cancel: CancellationToken) -> Self {
        Self {
            limits,
            cancel,
            password: None,
        }
    }

    pub fn with_password(
        limits: Limits,
        cancel: CancellationToken,
        password: Option<String>,
    ) -> Self {
        Self {
            limits,
            cancel,
            password,
        }
    }
}

/// Kết quả mở tài liệu: IR thuần và (nếu có) backend render theo trang (PDF).
pub struct OpenedDocument {
    pub ir: DocumentIr,
    /// Engine PDF giữ dữ liệu nguồn và render trang theo yêu cầu (E3).
    pub pdf: Option<Box<dyn PdfDocument>>,
}

/// Một bộ đọc định dạng. Crate định dạng chỉ cần cài đặt trait này.
pub trait FormatHandler: Send + Sync {
    fn id(&self) -> &'static str;
    fn probe(&self, source: &DocSource, hint: &OpenHint) -> ProbeResult;
    fn open(&self, source: &DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError>;
    /// Mở tài liệu kèm backend cần thiết (mặc định chỉ có IR).
    fn open_document(
        &self,
        source: &DocSource,
        ctx: &OpenContext,
    ) -> Result<OpenedDocument, OfficeError> {
        Ok(OpenedDocument {
            ir: self.open(source, ctx)?,
            pdf: None,
        })
    }
}

// ---------------------------------------------------------------------------
// Engine PDF (điểm mở rộng E3)
// ---------------------------------------------------------------------------

/// Engine mở tài liệu PDF và tạo `PdfDocument`. Có thể thay hayro bằng pdfium hoặc
/// engine khác qua cờ Cargo mà không sửa core hay UI.
pub trait PdfEngine: Send + Sync {
    fn id(&self) -> &'static str;
    fn open(
        &self,
        data: Arc<Vec<u8>>,
        limits: &Limits,
        cancel: &CancellationToken,
    ) -> Result<Box<dyn PdfDocument>, OfficeError>;
}

/// Tài liệu PDF đã mở: biết kích thước trang và render trang ra bitmap RGBA.
pub trait PdfDocument: Send + Sync {
    fn engine_id(&self) -> &'static str;
    fn page_count(&self) -> u32;
    fn page_sizes(&self) -> &[PageSize];
    /// Render một trang. `width_px > 0`; `height_px == 0` nghĩa là giữ đúng tỉ lệ trang.
    fn render_page(
        &self,
        page: u32,
        width_px: u32,
        height_px: u32,
        cancel: &CancellationToken,
    ) -> Result<Bitmap, OfficeError>;

    /// Dành cho tính năng tìm kiếm/trích văn bản sau này.
    fn extract_text(&self, _page: u32) -> Result<String, OfficeError> {
        Err(OfficeError::Unsupported {
            hint: Some("trích văn bản PDF chưa hỗ trợ".into()),
        })
    }
}

// ---------------------------------------------------------------------------
// Zip an toàn
// ---------------------------------------------------------------------------

/// Mở zip và kiểm tra giới hạn tổng quát (số mục, kích thước giải nén, tỉ lệ nén).
pub fn open_zip(source: &DocSource, limits: &Limits) -> Result<ZipArchive<File>, OfficeError> {
    let file = source.open()?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| OfficeError::corrupted(format!("zip: {e}")))?;
    if archive.len() > limits.max_zip_entries {
        return Err(OfficeError::limit(format!(
            "quá nhiều mục trong tệp nén ({})",
            archive.len()
        )));
    }
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let entry = archive
            .by_index_raw(i)
            .map_err(|e| OfficeError::corrupted(format!("zip entry: {e}")))?;
        let size = entry.size();
        if !entry.is_dir() && size > limits.max_entry_bytes {
            return Err(OfficeError::limit(format!(
                "mục quá lớn trong tệp nén: {}",
                entry.name()
            )));
        }
        total = total.saturating_add(size);
        if total > limits.max_uncompressed_bytes {
            return Err(OfficeError::limit("tổng dữ liệu giải nén quá lớn"));
        }
        let comp = entry.compressed_size().max(1);
        if size > 1_000_000 && size / comp > limits.max_compression_ratio {
            return Err(OfficeError::limit(format!(
                "tỉ lệ nén bất thường: {}",
                entry.name()
            )));
        }
    }
    Ok(archive)
}

/// Đọc một mục zip (nếu có) với giới hạn kích thước và kiểm tra hủy.
pub fn read_zip_entry(
    archive: &mut ZipArchive<File>,
    name: &str,
    max_bytes: u64,
    cancel: &CancellationToken,
) -> Result<Option<Vec<u8>>, OfficeError> {
    let mut entry = match archive.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(OfficeError::corrupted(format!("{name}: {e}"))),
    };
    if entry.size() > max_bytes {
        return Err(OfficeError::limit(format!("{name} quá lớn")));
    }
    let mut buf: Vec<u8> = Vec::with_capacity(entry.size().min(4 * 1024 * 1024) as usize);
    let mut chunk = [0u8; 64 * 1024];
    loop {
        cancel.check()?;
        let n = entry
            .read(&mut chunk)
            .map_err(|e| OfficeError::corrupted(format!("{name}: {e}")))?;
        if n == 0 {
            break;
        }
        if buf.len() as u64 + n as u64 > max_bytes {
            return Err(OfficeError::limit(format!("{name} quá lớn")));
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Ok(Some(buf))
}

/// Đọc một mục XML thành chuỗi (giải mã UTF-8/UTF-16 có BOM).
pub fn read_xml_entry(
    archive: &mut ZipArchive<File>,
    name: &str,
    limits: &Limits,
    cancel: &CancellationToken,
) -> Result<Option<String>, OfficeError> {
    match read_zip_entry(archive, name, limits.max_xml_bytes, cancel)? {
        Some(bytes) => Ok(Some(decode_text(&bytes))),
        None => Ok(None),
    }
}

// ---------------------------------------------------------------------------
// XML an toàn
// ---------------------------------------------------------------------------

/// Từ chối DTD/ENTITY và giới hạn số nút; trả về cây DOM chỉ đọc.
pub fn parse_xml<'a>(text: &'a str, limits: &Limits) -> Result<Document<'a>, OfficeError> {
    // Soi phần đầu theo byte ASCII; không cắt chuỗi UTF-8 để tránh panic.
    let probe_len = text.len().min(8192);
    let probe = text.as_bytes()[..probe_len].to_ascii_lowercase();
    let has = |needle: &[u8]| probe.windows(needle.len()).any(|w| w == needle);
    if has(b"<!doctype") || has(b"<!entity") {
        return Err(OfficeError::limit("DTD/ENTITY trong XML bị từ chối"));
    }
    let opts = ParsingOptions {
        allow_dtd: false,
        nodes_limit: limits.xml_nodes_limit,
    };
    Document::parse_with_options(text, opts)
        .map_err(|e| OfficeError::corrupted(format!("xml: {e}")))
}

/// Lấy thuộc tính theo tên cục bộ (bỏ qua namespace).
pub fn attr<'a, 'input: 'a>(node: Node<'a, 'input>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}

/// Con phần tử trực tiếp đầu tiên có tên cục bộ cho trước.
pub fn child<'a, 'input: 'a>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

/// Các con phần tử trực tiếp có tên cục bộ cho trước.
pub fn children_named<'a, 'input: 'a>(node: Node<'a, 'input>, name: &str) -> Vec<Node<'a, 'input>> {
    node.children()
        .filter(|n| n.is_element() && n.tag_name().name() == name)
        .collect()
}

/// Hậu duệ phần tử đầu tiên có tên cục bộ cho trước.
pub fn descendant<'a, 'input: 'a>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.descendants()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

// ---------------------------------------------------------------------------
// Văn bản, màu, ảnh
// ---------------------------------------------------------------------------

/// Giải mã văn bản: UTF-8 (có/không BOM), UTF-16 LE/BE có BOM; còn lại thay thế lỗi.
pub fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        decode_utf16(&bytes[2..], true)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        decode_utf16(&bytes[2..], false)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn decode_utf16(bytes: &[u8], le: bool) -> String {
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs
        .iter()
        .map(|c| {
            if le {
                u16::from_le_bytes(*c)
            } else {
                u16::from_be_bytes(*c)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// MIME ảnh theo đuôi tệp.
pub fn image_mime(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "bmp" => Some("image/bmp"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}
