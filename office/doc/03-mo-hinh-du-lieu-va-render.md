# 03 — Mô hình dữ liệu (IR) và chiến lược render

## 3.1 Nguyên tắc của IR

- **Trung lập với parser và UI**: IR không chứa kiểu của crate đọc (zip, calamine, hayro, …), không chứa kiểu Android/Compose.
- **Đủ cho mục đích xem, mở đường cho sửa**: IR là dữ liệu thuần, `serde` được, clone/sửa được trong bộ nhớ. MVP chỉ đọc; sau này muốn chú thích/chỉnh sửa thì thao tác trên IR và ghi ra bản sao.
- **Có phiên bản**: `schema_version: u32` ở gốc; mọi thay đổi phá vỡ tương thích phải tăng số và ghi ADR. Cache/thứ tự hóa dùng IR phải kiểm tra phiên bản.
- **Thua thiệt có ghi chép**: cấu trúc không biểu diễn được thì thay bằng nút thay thế (`Fallback`) kèm văn bản thay thế + `Warning`, không bỏ im lặng.
- **Đơn vị**: độ dài dùng `f32` theo **point (1/72 inch)** cho trang/slide (đổi từ EMU: `emu / 12700.0`, từ twip: `twip / 20.0`); màu `u32` RGBA; ảnh tham chiếu qua `AssetId`, byte ảnh nằm trong `AssetStore` riêng để IR nhẹ và serialize được.

## 3.2 Kiểu gốc (phác thảo)

```rust
pub struct DocumentIr {
    pub schema_version: u32,
    pub meta: DocumentMeta,      // tiêu đề, tác giả, định dạng gốc, số trang/slide/sheet, ngôn ngữ
    pub body: DocumentBody,
    pub assets: AssetStore,      // ảnh, font nhúng (nếu dùng), dữ liệu nhị phân khác
}

pub enum DocumentBody {
    Flow(FlowDoc),        // DOCX, ODT, TXT, MD
    Paged(PagedDoc),      // PPTX, ODP (sau này)
    Sheet(SheetDoc),      // XLSX, CSV, ODS (sau này)
    Pdf(PdfRef),          // tham chiếu: engine PDF giữ tài liệu, IR chỉ có metadata trang
}

pub struct DocumentMeta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub source_format: FormatId,        // "docx", "pdf", ...
    pub page_count: Option<u32>,        // trang PDF hoặc số slide
    pub sheet_count: Option<u32>,
    pub language: Option<String>,
    pub warnings: Vec<Warning>,
}

pub struct Warning { pub code: WarningCode, pub message: String, pub location: Option<String> }
```

## 3.3 `Flow` — tài liệu dạng dòng chảy (DOCX, TXT, MD)

```rust
pub struct FlowDoc { pub blocks: Vec<FlowBlock>, pub page: PageSetup } // khổ giấy, lề (chỉ để tham khảo)

pub enum FlowBlock {
    Heading { level: u8, content: Vec<Inline> },
    Paragraph { style: ParagraphStyle, content: Vec<Inline> },
    ListItem { level: u8, ordered: bool, marker: Option<String>, content: Vec<Inline> },
    Table { rows: Vec<TableRow>, col_widths: Vec<f32>, header_rows: u32 },
    Image { asset: AssetId, alt: Option<String>, size: Option<(f32, f32)>, align: Align },
    PageBreak,
    Quote(Vec<FlowBlock>),
    CodeBlock { text: String },
    Fallback { kind: String, alt: Option<String> }, // SmartArt, equation, chart, embedded object, ...
    HorizontalRule,
}

pub struct TableRow { pub cells: Vec<TableCell> }        // ô gộp: span ngang + origin cho ô gộp dọc
pub struct TableCell { pub col_span: u32, pub row_span: u32, pub shaded: bool, pub blocks: Vec<FlowBlock> }

pub enum Inline {
    Text { text: String, style: TextStyle },
    LineBreak,
    Image { asset: AssetId, alt: Option<String>, size: Option<(f32, f32)> },
    NoteRef { id: u32 }, // số chú thích cuối trang (nội dung ở phần notes nếu có)
}

pub struct TextStyle {
    pub bold: bool, pub italic: bool, pub underline: bool, pub strike: bool,
    pub code: bool, pub superscript: bool, pub subscript: bool,
    pub size_pt: Option<f32>,
    pub color: Option<u32>,
    pub highlight: Option<u32>,
    pub font: Option<String>,
    pub href: Option<String>, // chỉ lưu để hiển thị, không tự mở
}
```

**Bỏ qua có chủ ý ở MVP**: bố cục trang chính xác (vị trí tuyệt đối, text box nổi, cột báo chí, ngắt dòng mềm chính xác), trường động (ngày, số trang), chú thích chân trang lồng phức tạp. Văn bản trong text box được đưa vào cuối đoạn tương ứng hoặc nút `Fallback`.

**Pipeline DOCX**:

1. Mở tệp bằng `zip` với giới hạn an toàn (tổng byte giải nén, số mục, tỉ lệ nén — xem `doc/07`).
2. Đọc `[Content_Types].xml`, `_rels/.rels` → tìm phần thân chính (`word/document.xml`), không dựa vào tên cố định.
3. Đọc `word/styles.xml`, `word/numbering.xml`, `word/theme/theme1.xml`, `word/_rels/document.xml.rels`, media, header/footer (chèn vào đầu/cuối hoặc bỏ qua có cảnh báo).
4. Duyệt `document.xml` bằng `quick-xml` (streaming, không dựng DOM): `w:body` → `w:p`, `w:tbl`, `w:sectPr`; trong đoạn: `w:r` → `w:t`, `w:br`, `w:tab`, `w:drawing` (ảnh), `w:fldSimple`, `w:hyperlink`; giải `rPr`/`pPr` kế thừa style (docDefaults → style → run).
5. Danh sách: `w:numPr` + định nghĩa `numbering.xml` → xác định marker gạch đầu dòng/số thứ tự (chỉ cần chuỗi marker hiển thị).
6. Bảng: lưới `w:tblGrid`, `w:gridSpan`, `w:vMerge`, độ rộng cột → `FlowBlock::Table`.
7. Ảnh: `a:blip/@r:embed` → `word/media/...` qua rels → `AssetStore`; kích thước từ `wp:extent`.
8. Công thức OMML, SmartArt (`word/diagrams`), chart, đối tượng nhúng → `Fallback` (lấy `wp:docPr/@descr` hoặc `@name` làm alt).
9. Sinh HTML + CSS: `office-render::flow_html` (xem 3.6).

**Pipeline TXT/MD**: đọc byte → phát hiện BOM/UTF-8/UTF-16; nếu không phải UTF-8 hợp lệ thì giải mã có thay thế (encoding crate hoặc bảng Windows-1252/1258 cho tiếng Việt — chốt khi triển khai). MD: chỉ hỗ trợ tập con (tiêu đề, đoạn, danh sách, code, nhấn mạnh, bảng đơn giản, link hiển thị dạng chữ) bằng bộ đọc tối giản hoặc crate nhỏ.

## 3.4 `Sheet` — bảng tính (XLSX, CSV)

```rust
pub struct SheetDoc { pub sheets: Vec<SheetMeta>, pub date1904: bool, /* ... */ }
pub struct SheetMeta { pub name: String, pub state: SheetState, pub index: u32, // visible/hidden/veryHidden
                       pub dim: CellRange, pub frozen: Option<Freeze> }

pub struct CellRange { pub first_row: u32, pub first_col: u32, pub last_row: u32, pub last_col: u32 } // 0-based, bao gồm

pub struct Cell {
    pub value: CellValue,         // Empty | Number(f64) | Text(String) | Bool(bool) | Error(String) | DateTime(f64, DateKind)
    pub display: String,          // chuỗi đã định dạng để vẽ (từ cached value + number format)
    pub style: CellStyle,
    pub formula: Option<String>,  // chỉ để tham khảo/tương lai, KHÔNG đánh giá
}

pub struct CellStyle {
    pub bold: bool, pub italic: bool, pub underline: bool,
    pub font_size_pt: Option<f32>, pub font_color: Option<u32>, pub fill: Option<u32>,
    pub h_align: Option<HAlign>, pub v_align: Option<VAlign>, pub wrap: bool,
    pub border: CellBorders, pub num_fmt: NumFmtKind, // General/Number/Date/Percent/Currency/Text...
}
```

**Chiến lược đọc XLSX**:

- `calamine` cho giá trị ô, chuỗi công thức đã tính sẵn (cached value), ngày tháng, và (nếu bản dùng có hỗ trợ) chuỗi đã định dạng. **Không đánh giá công thức**: ô công thức hiển thị giá trị cache; nếu tệp không có cache (ví dụ do một số công cụ ghi ra) thì hiển thị ô trống kèm đánh dấu "công thức chưa có giá trị".
- Phần calamine không cung cấp đủ (style ô, merge, độ rộng cột/chiều cao dòng, trạng thái ẩn, freeze pane, ngày 1904): đọc bổ sung trực tiếp `xl/worksheets/sheetN.xml`, `xl/styles.xml`, `xl/workbook.xml` bằng `quick-xml`. Đây là phần việc chính, không phải phụ.
- **Không nạp cả sổ vào bộ nhớ nếu tệp lớn**: nạp metadata toàn sổ + trang tính đang xem; khi đổi trang thì nhả trang cũ (có LRU vài trang). Với tệp nhỏ thì nạp sẵn mọi trang cho mượt.
- Tệp `.xlsm` xem như `.xlsx`, bỏ qua macro (không bao giờ thực thi).
- CSV: một trang tính; đoán dấu phân cách; mọi ô là văn bản hoặc số theo kiểu đơn giản; giới hạn số dòng/cột theo `Limits`.

**Mô hình hiển thị (viewport)**:

```rust
pub struct ViewportRequest { pub sheet: u32, pub rows: (u32, u32), pub cols: (u32, u32), pub dpr: f32 }
pub struct ViewportDto {
    pub row_heights_px: Vec<f32>, pub col_widths_px: Vec<f32>,
    pub frozen_rows: u32, pub frozen_cols: u32,
    pub cells: Vec<CellDto>,           // (row, col, display, style, span, is_merge_origin, clipped)
    pub total_rows: u32, pub total_cols: u32,
}
```

- Rust tính kích thước hiển thị (độ rộng cột theo ký tự → px, chiều cao dòng, làm tròn) và chỉ trả các ô giao với vùng yêu cầu, kèm ô gộp liên quan.
- Kotlin vẽ lưới ảo hóa từ DTO này (chữ, nền, viền cơ bản, cắt chữ theo ô); căn lề và xuống dòng có thể dùng khả năng của Compose, nhưng **quyết định** (giá trị hiển thị, style, kích thước) do Rust đưa ra.
- Cột/dòng ẩn, độ rộng mặc định khi thiếu khai báo, giới hạn hiển thị (ví dụ tối đa 1.048.576 dòng như Excel nhưng chỉ vẽ vùng nhìn thấy) do Rust xử lý.

## 3.5 `Paged` — tài liệu theo trang/slide (PPTX)

```rust
pub struct PagedDoc { pub slides: Vec<Slide>, pub size_pt: (f32, f32), pub theme: Theme }
pub struct Slide {
    pub shapes: Vec<Shape>,            // theo thứ tự z (sau vẽ đè trước)
    pub background: Option<Fill>,
    pub notes: Option<String>,         // ghi chú người nói (hiển thị dạng văn bản ở giai đoạn sau)
    pub hidden: bool,
}
pub struct Transform { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub rot_deg: f32, pub flip_h: bool, pub flip_v: bool }
pub struct Shape { pub id: u32, pub name: Option<String>, pub transform: Transform, pub hidden: bool, pub fill: Option<Fill>, pub line: Option<Line>, pub geom: ShapeGeom }
pub enum ShapeGeom {
    Rect { radius: Option<f32> },
    Ellipse,
    CustomPath(Vec<PathCmd>),          // custGeom: M/L/C/Z (một tập con; còn lại → Fallback)
    Text { paragraphs: Vec<TextParagraph>, anchor: VAnchor, insets: Edges, wrap: WrapMode, autofit: Autofit },
    Picture { asset: AssetId, crop: Option<Crop>, alt: Option<String> },
    Table { rows: Vec<TableRow>, col_widths: Vec<f32>, row_heights: Vec<f32> },
    Group { children: Vec<Shape>, child_space: Transform },
    Fallback { kind: String, alt: Option<String> }, // chart, SmartArt, OLE, equation, media
}
pub enum Fill { Solid(u32), Gradient(Vec<GradientStop>, f32), None }
```

**Pipeline PPTX**:

1. `zip` an toàn → `ppt/presentation.xml` (kích thước slide `p:sldSz` EMU, thứ tự `p:sldIdLst`), `ppt/_rels/presentation.xml.rels` → đường dẫn từng slide.
2. `ppt/slideMasters/*`, `ppt/slideLayouts/*`: dựng chuỗi kế thừa placeholder (slide → layout → master): vị trí, kích thước, định dạng chữ, màu, kiểu bullet. Đây là phần dễ sai nhất; làm theo đúng thứ tự ghi đè.
3. `ppt/theme/theme1.xml`: bảng màu (`dk1`, `lt1`, `accent1..6`, …) và font theo script (Latin/complex/eastAsia); ánh xạ `schemeClr` + `lumMod`/`lumOff`/`tint`/`shade` (làm phần lớn, phần lạ → màu gần nhất + cảnh báo).
4. Duyệt từng slide: `p:sp` (text/shape), `p:pic`, `p:graphicFrame` (bảng; chart → Fallback), `p:grpSp` (nhóm + phép biến đổi `chOff/chExt`), `p:cxnSp` (đường nối). Bỏ qua `p:timing` (hiệu ứng chuyển/động: hiển thị trạng thái cuối cùng của mọi đối tượng).
5. Text: `a:p` → `a:r`/`a:br`/`a:fld`, thuộc tính `rPr`/`pPr`/`defRPr`/`lvl`/bullet `buChar`/`buAutoNum`; `bodyPr` → `wrap`, `anchor`, `insets`, `normAutofit` (chỉ áp dụng bước giảm cỡ đơn giản hoặc bỏ qua có cảnh báo).
6. Ảnh: từ `ppt/media/*` qua rels; crop (`a:srcRect`) và xoay/lật áp dụng khi vẽ.
7. Sinh `PagedDoc`.

**Renderer `Paged` (trong `office-render`)**:

- Đầu vào: `Slide`, `scale` (px/pt), vùng cần vẽ. Đầu ra: bitmap RGBA.
- Hình khối: `tiny-skia` (path, fill, stroke, gradient, clip, blend cơ bản).
- Chữ: `parley` hoặc `cosmic-text` + `rustybuzz` + `fontdb` + `swash` (chọn một bộ khi triển khai) để đo, ngắt dòng, định hình (kể cả tiếng Việt có dấu — bắt buộc kiểm thử với văn bản tiếng Việt), vẽ glyph. Font: font hệ thống Android (đọc qua đường dẫn hệ thống hoặc trích xuất), bổ sung font đóng gói sẵn (xem `doc/05`).
- Nhóm: vẽ con trong hệ tọa độ nhóm sau khi áp phép biến đổi; clip theo khung nếu có.
- Bảng: lưới + văn bản trong ô (tái sử dụng đoạn văn của Text).
- Trang quá lớn/mục tiêu zoom cao: render theo ô hoặc trả bitmap lớn có giới hạn cạnh tối đa (ví dụ 4096 px) và Kotlin phóng to tạm khi vượt.
- **Giới hạn đã biết**: hiệu ứng đổ bóng/3D, gradient phức tạp, WordArt, chart/SmartArt thật, hiệu ứng động, một số kiểu khung đặc biệt → hiển thị phẳng/`Fallback` + cảnh báo. Ghi rõ trong tài liệu cho người dùng.

## 3.6 `Flow` → HTML

- Rust sinh một tài liệu HTML5 hoàn chỉnh trong bộ nhớ: `<style>` nội tuyến với CSS do mình viết (không lấy CSS từ tệp), các khối `<h1>..<h6>`, `<p>`, `<ul>/<ol>`, `<table>`, `<figure>/<img>`, `<blockquote>`, `<pre>`, `<hr>`, lớp `.fallback` cho đối tượng thay thế.
- Ảnh: thẻ `<img>` trỏ tới `https://noffice.invalid/asset/<id>`; Kotlin phục vụ byte ảnh từ Rust qua `shouldInterceptRequest` (không ghi ra bộ nhớ ngoài; có thể ghi cache nội bộ nếu ảnh lớn).
- Dark mode: CSS dùng biến theo `prefers-color-scheme`; màu chữ do tệp chỉ định được giữ tương phản hợp lý (đảo sáng/tối có kiểm soát hoặc giữ nền trắng như trang giấy — chốt khi làm UI).
- Chọn/copy văn bản: có sẵn của WebView; tắt mọi tương tác khác.
- Vì sao không tự vẽ Flow bằng `tiny-skia` ở MVP: bố cục văn bản dài, bảng biểu, ngắt dòng, chọn văn bản là công việc lớn; WebView giải quyết sẵn với chi phí thấp và chất lượng cao. Nếu sau này cần bản thuần Rust (không WebView), chỉ cần thay `FlowRenderer` bằng một renderer khác trả bitmap/display list — IR không đổi (xem `doc/04`).

## 3.7 `Pdf` — engine PDF

```rust
pub struct PdfRef { pub pages: Vec<PageSize> } // kích thước trang theo point (PdfDoc có engine riêng)

// Trong office-common (ADR-011) để core chỉ biết trait, không phụ thuộc crate engine:
pub trait PdfEngine: Send + Sync {
    fn id(&self) -> &'static str;
    fn open(&self, data: Arc<Vec<u8>>, limits: &Limits, cancel: &CancellationToken)
        -> Result<Box<dyn PdfDocument>, OfficeError>;
}
pub trait PdfDocument: Send + Sync {
    fn engine_id(&self) -> &'static str;
    fn page_count(&self) -> u32;
    fn page_sizes(&self) -> &[PageSize];
    fn render_page(&self, page: u32, width_px: u32, height_px: u32, cancel: &CancellationToken)
        -> Result<Bitmap, OfficeError>; // height_px == 0: giữ tỉ lệ trang
    fn extract_text(&self, _page: u32) -> Result<String, OfficeError> { Err(OfficeError::Unsupported { .. }) } // tương lai
}
```

- `office-pdf::PdfHandler` cài `FormatHandler` (probe magic `%PDF-` rồi tới đuôi `.pdf`; lỗi cấu trúc → `Corrupted`, lỗi giải mã → `Encrypted`). `office-core` bật handler này bằng cờ Cargo `format-pdf`; `office-pdf` bật engine mặc định bằng cờ `pdf-hayro`.
- `hayro` 0.10.0: `Pdf` là `Send + Sync`; backend giữ `Pdf` đã phân tích từ `Arc<Vec<u8>>` (zero-copy qua `PdfData::from(Arc<T>)`) cùng kích thước trang, mỗi lần render tạo `RenderCache` cục bộ và render ảnh nền trắng (`PixmapSettings { x_scale, y_scale, bg_color: WHITE }`) ra RGBA không nhân trước (`take_rgba8(ImageAlphaType::Alpha)`). `Session` cache LRU bitmap theo byte (96 MiB) và kiểm tra `CancellationToken` trước khi render.
- Kích thước đầu ra: `scale = min(width_px / w_pt, height_px / h_pt hoặc width_px / w_pt, max_render_dim / max(w_pt, h_pt))`; bitmap thực tế có thể lệch ±1 px do làm tròn của hayro — UI dùng tỉ lệ từ `PageSize`.

- **Mặc định: `hayro`** (Rust thuần, CPU, không cần GPU/C++): render trang ra bitmap; giấy phép MIT/Apache-2.0. Tại thời điểm 12/2026 crate đang phát triển nhanh và được đánh giá là renderer PDF Rust thuần đầy đủ nhất, nhưng **còn giới hạn**: PDF mã hóa, một số nhóm trong suốt/knockout, font không nhúng (cần font thay thế đóng gói), API có thể thay đổi. Phải kiểm chứng lại khi triển khai.
- **Dự phòng: `pdfium-render`** (bọc PDFium của Chromium, BSD-3-Clause): độ trung thực cao, xử lý được nhiều PDF khó; đổi lại thêm thư viện native C++ (kích thước APK, build NDK phức tạp hơn, phải đảm bảo căn trang 16 KB). Bật bằng cờ Cargo `pdf-pdfium`, cùng trait; có thể dùng làm engine chính hoặc fallback khi hayro lỗi/không hỗ trợ (ví dụ PDF mã hóa) nếu chọn đóng gói cả hai.
- **Bị loại**: MuPDF (AGPL), Poppler (GPL), `PdfRenderer` của Android (không phải Rust, kết quả phụ thuộc thiết bị — chỉ cân nhắc làm phương án khẩn cấp nếu hayro/pdfium đều thất bại).
- Kết quả render: bitmap RGBA kích thước `ceil(page_pt * scale)`; giới hạn cạnh tối đa; trang quá lớn → Kotlin yêu cầu theo ô (`target`) và ghép hoặc vẽ từng ô.
- Không tự ý nạp toàn bộ tài liệu: engine giữ nguồn và giải mã lười theo trang nếu hỗ trợ.

## 3.8 Bảng tổng hợp render theo định dạng

| Định dạng | IR | Rust làm gì | Kotlin/UI làm gì | Cache |
|---|---|---|---|---|
| PDF | `PdfRef` | Engine render trang → bitmap RGBA | Vẽ bitmap, cuộn, zoom, yêu cầu trang lân cận | Bitmap theo (trang, scale) |
| PPTX | `Paged` | Dựng layout slide, raster hóa → bitmap | Vẽ bitmap, chuyển slide, zoom | Bitmap theo (slide, scale) |
| DOCX/TXT/MD | `Flow` | Sinh HTML+CSS, cung cấp ảnh | WebView chỉ đọc hiển thị | HTML + ảnh trong session |
| XLSX/CSV | `Sheet` | Tính viewport, chuỗi hiển thị, style, kích thước | Lưới ảo hóa vẽ ô | Trang tính đang xem |
