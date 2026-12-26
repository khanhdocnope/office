//! Mô hình tài liệu trung lập (Document IR) của Noffice.
//!
//! IR không phụ thuộc crate đọc định dạng nào và không phụ thuộc UI.
//! Mọi độ dài dùng đơn vị point (1/72 inch); màu dùng RGB `0xRRGGBB`.

use std::collections::BTreeMap;

/// Phiên bản lược đồ IR. Tăng khi thay đổi phá vỡ tương thích.
pub const SCHEMA_VERSION: u32 = 1;

/// Loại tài liệu quyết định view nào sẽ hiển thị.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Flow,
    Paged,
    Sheet,
    Pdf,
}

impl DocumentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DocumentKind::Flow => "flow",
            DocumentKind::Paged => "paged",
            DocumentKind::Sheet => "sheet",
            DocumentKind::Pdf => "pdf",
        }
    }
}

/// Cảnh báo mềm: tài liệu vẫn xem được nhưng có phần được đơn giản hóa.
#[derive(Debug, Clone)]
pub struct Warning {
    pub code: String,
    pub message: String,
    pub location: Option<String>,
}

impl Warning {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            location: None,
        }
    }
}

/// Tài nguyên nhị phân (ảnh, …) được IR tham chiếu bằng chỉ số.
#[derive(Debug, Clone)]
pub struct Asset {
    pub id: u32,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct AssetStore {
    items: Vec<Asset>,
}

impl AssetStore {
    pub fn add(&mut self, mime: impl Into<String>, data: Vec<u8>) -> u32 {
        let id = self.items.len() as u32;
        self.items.push(Asset {
            id,
            mime: mime.into(),
            data,
        });
        id
    }

    pub fn get(&self, id: u32) -> Option<&Asset> {
        self.items.get(id as usize)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn total_bytes(&self) -> u64 {
        self.items.iter().map(|a| a.data.len() as u64).sum()
    }
}

#[derive(Debug, Clone, Default)]
pub struct DocumentMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub source_format: String,
    pub page_count: Option<u32>,
    pub slide_count: Option<u32>,
    pub sheet_count: Option<u32>,
    pub language: Option<String>,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone)]
pub struct DocumentIr {
    pub schema_version: u32,
    pub meta: DocumentMeta,
    pub body: DocumentBody,
    pub assets: AssetStore,
}

impl Default for DocumentIr {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            meta: DocumentMeta::default(),
            body: DocumentBody::Flow(FlowDoc::default()),
            assets: AssetStore::default(),
        }
    }
}

impl DocumentIr {
    pub fn kind(&self) -> DocumentKind {
        match &self.body {
            DocumentBody::Flow(_) => DocumentKind::Flow,
            DocumentBody::Paged(_) => DocumentKind::Paged,
            DocumentBody::Sheet(_) => DocumentKind::Sheet,
            DocumentBody::Pdf(_) => DocumentKind::Pdf,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DocumentBody {
    Flow(FlowDoc),
    Paged(PagedDoc),
    Sheet(SheetDoc),
    Pdf(PdfRef),
}

// ---------------------------------------------------------------------------
// Flow — tài liệu dạng dòng chảy (DOCX, TXT, MD)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct FlowDoc {
    pub blocks: Vec<FlowBlock>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Default)]
pub struct ParagraphStyle {
    pub align: Option<Align>,
}

#[derive(Debug, Clone)]
pub enum FlowBlock {
    Heading {
        level: u8,
        content: Vec<Inline>,
    },
    Paragraph {
        style: ParagraphStyle,
        content: Vec<Inline>,
    },
    ListItem {
        level: u8,
        ordered: bool,
        marker: Option<String>,
        content: Vec<Inline>,
    },
    Table {
        col_widths: Vec<f32>,
        header_rows: u32,
        rows: Vec<TableRow>,
    },
    Image {
        asset: u32,
        alt: Option<String>,
        width_pt: Option<f32>,
        height_pt: Option<f32>,
    },
    PageBreak,
    Quote(Vec<FlowBlock>),
    CodeBlock(String),
    Fallback {
        kind: String,
        alt: Option<String>,
    },
    HorizontalRule,
}

#[derive(Debug, Clone, Default)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
}

#[derive(Debug, Clone, Default)]
pub struct TableCell {
    pub col_span: u32,
    pub row_span: u32,
    pub shaded: Option<u32>,
    pub blocks: Vec<FlowBlock>,
}

#[derive(Debug, Clone)]
pub enum Inline {
    Text {
        text: String,
        style: TextStyle,
    },
    LineBreak,
    Image {
        asset: u32,
        alt: Option<String>,
        width_pt: Option<f32>,
        height_pt: Option<f32>,
    },
}

#[derive(Debug, Clone, Default)]
pub struct TextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub code: bool,
    pub superscript: bool,
    pub subscript: bool,
    pub size_pt: Option<f32>,
    /// RGB `0xRRGGBB`.
    pub color: Option<u32>,
    /// RGB `0xRRGGBB`.
    pub highlight: Option<u32>,
    pub font: Option<String>,
    /// Liên kết chỉ để hiển thị, không tự động mở.
    pub href: Option<String>,
}

impl TextStyle {
    pub fn plain(text: &str) -> Inline {
        Inline::Text {
            text: text.to_string(),
            style: TextStyle::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Sheet — bảng tính (XLSX, CSV)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct SheetDoc {
    pub sheets: Vec<Sheet>,
    pub date1904: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub name: String,
    pub hidden: bool,
    pub rows: u32,
    pub cols: u32,
    /// Độ rộng cột (dp) cho các cột khai báo riêng.
    pub col_widths: BTreeMap<u32, f32>,
    /// Chiều cao dòng (dp) cho các dòng khai báo riêng.
    pub row_heights: BTreeMap<u32, f32>,
    pub default_col_width: f32,
    pub default_row_height: f32,
    pub frozen_rows: u32,
    pub frozen_cols: u32,
    pub merges: Vec<MergeRange>,
    pub cells: BTreeMap<(u32, u32), Cell>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeRange {
    /// 0-based, bao gồm cả hai đầu.
    pub r0: u32,
    pub c0: u32,
    pub r1: u32,
    pub c1: u32,
}

#[derive(Debug, Clone, Default)]
pub enum CellValue {
    #[default]
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error(String),
    /// Số serial ngày kiểu Excel.
    DateTime(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumFmtKind {
    #[default]
    General,
    Number,
    Date,
    Time,
    Percent,
    Currency,
    Text,
}

/// Bitmask viền ô: 1 = trái, 2 = phải, 4 = trên, 8 = dưới.
pub const BORDER_LEFT: u8 = 1;
pub const BORDER_RIGHT: u8 = 2;
pub const BORDER_TOP: u8 = 4;
pub const BORDER_BOTTOM: u8 = 8;

#[derive(Debug, Clone, Default)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub size_pt: Option<f32>,
    /// RGB `0xRRGGBB`.
    pub color: Option<u32>,
    /// RGB `0xRRGGBB`.
    pub fill: Option<u32>,
    pub h_align: Option<HAlign>,
    pub v_align: Option<VAlign>,
    pub wrap: bool,
    pub borders: u8,
    pub num_fmt: NumFmtKind,
}

#[derive(Debug, Clone, Default)]
pub struct Cell {
    pub value: CellValue,
    /// Chuỗi đã định dạng để hiển thị.
    pub display: String,
    pub style: CellStyle,
    /// Công thức gốc (chỉ tham khảo, không đánh giá).
    pub formula: Option<String>,
}

// ---------------------------------------------------------------------------
// Paged — tài liệu theo trang/slide (PPTX)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct PagedDoc {
    pub slides: Vec<Slide>,
    pub width_pt: f32,
    pub height_pt: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Slide {
    pub shapes: Vec<Shape>,
    /// RGB `0xRRGGBB`.
    pub background: Option<u32>,
    pub notes: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rot_deg: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Transform {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

#[derive(Debug, Clone)]
pub struct Shape {
    pub id: u32,
    pub name: Option<String>,
    pub transform: Transform,
    pub hidden: bool,
    pub fill: Option<Fill>,
    pub line: Option<Line>,
    pub geom: ShapeGeom,
}

#[derive(Debug, Clone)]
pub enum Fill {
    Solid(u32),
    None,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub color: u32,
    pub width_pt: f32,
}

#[derive(Debug, Clone)]
pub enum ShapeGeom {
    Rect {
        radius: Option<f32>,
    },
    Ellipse,
    /// Đường thẳng từ (x, y) tới (x + w, y + h) trong khung transform.
    Line,
    /// Đường cong tùy chỉnh, toạ độ chuẩn hóa 0..1 trong khung transform.
    CustomPath(Vec<PathCmd>),
    Text {
        paragraphs: Vec<TextParagraph>,
        anchor: VAnchor,
        inset_l: f32,
        inset_t: f32,
        inset_r: f32,
        inset_b: f32,
        wrap: bool,
    },
    Picture {
        asset: u32,
        crop: Option<Crop>,
        alt: Option<String>,
    },
    Table {
        table: TableData,
    },
    Fallback {
        kind: String,
        alt: Option<String>,
    },
}

#[derive(Debug, Clone, Copy)]
pub enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    /// Toạ độ chuẩn hóa của điểm điều khiển thứ nhất và thứ hai, điểm cuối.
    CurveTo(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Debug, Clone, Default)]
pub struct TextParagraph {
    pub runs: Vec<TextRun>,
    pub align: Option<HAlign>,
    pub level: u8,
    pub bullet: Option<String>,
    pub space_before_pt: f32,
}

#[derive(Debug, Clone)]
pub struct TextRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub size_pt: f32,
    /// RGB `0xRRGGBB`.
    pub color: u32,
    pub font: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAnchor {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Crop {
    pub l: f32,
    pub t: f32,
    pub r: f32,
    pub b: f32,
}

#[derive(Debug, Clone, Default)]
pub struct TableData {
    pub col_widths: Vec<f32>,
    pub row_heights: Vec<f32>,
    pub rows: Vec<Vec<TableCellData>>,
}

#[derive(Debug, Clone, Default)]
pub struct TableCellData {
    pub fill: Option<u32>,
    pub paragraphs: Vec<TextParagraph>,
}

// ---------------------------------------------------------------------------
// Pdf — tham chiếu tới engine PDF
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
pub struct PageSize {
    pub w_pt: f32,
    pub h_pt: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PdfRef {
    pub pages: Vec<PageSize>,
}
