# 04 — Các "cửa sau" để nâng cấp

Mục tiêu: MVP nhỏ, chỉ xem, nhưng **không tự khóa mình**. Mọi điểm mở rộng dưới đây phải tồn tại ngay từ khung đầu tiên (dù phần cài đặt chỉ có một lựa chọn duy nhất), với chi phí gần bằng 0. Ngược lại, không thêm cơ chế nào ngoài danh sách này khi chưa có nhu cầu thật.

## 4.1 Sáu điểm mở rộng

### E1. Registry handler + capability flag

```rust
pub trait FormatHandler: Send + Sync {
    fn id(&self) -> FormatId;
    fn probe(&self, head: &[u8], hint: &OpenHint) -> ProbeResult; // NoMatch | Weak | Strong
    fn open(&self, source: DocSource, ctx: &OpenContext) -> Result<DocumentIr, OfficeError>;
}

#[derive(Clone, Copy, PartialEq)]
pub enum Capability { View, Search, ExtractText, Thumbnail, Annotate, Edit, ExportPdf, Print }
```

- `FormatRegistry` ghép handler theo cờ Cargo (`format-pdf`, `format-docx`, `format-xlsx`, `format-pptx`, `format-flow-text`). Thêm định dạng = thêm crate + một dòng đăng ký + một cờ; **không sửa** core hay UI.
- `DocumentInfo.capabilities` cho UI biết cái gì đang bật. MVP luôn là `[View]`. Khi thêm tìm kiếm, handler/renderer khai báo `Search`; UI bật nút tương ứng mà không cần biết định dạng nào.
- UI không bao giờ `match` theo đuôi tệp hay tên định dạng; chỉ dựa vào `DocumentKind` và `Capabilities`.

### E2. IR có phiên bản, serialize được, sửa được trong bộ nhớ

- `DocumentIr`, `FlowDoc`, `PagedDoc`, `SheetDoc` đều `Serialize + Deserialize + Clone`. Dùng được cho: cache trên đĩa (nếu sau này muốn), công cụ `office-cli`, test golden dạng JSON, và **chỉnh sửa**.
- `schema_version` kiểm tra khi đọc lại. Thêm trường dùng `#[serde(default)]`; đổi nghĩa phá vỡ tương thích thì tăng phiên bản + ADR.
- Chỉnh sửa tương lai = thao tác trên IR (sửa `Inline::Text`, `Cell.display/value`, thêm `Shape`) rồi ghi ra **bản sao** qua một writer mới. Không cần đổi parser hay UI xem.
- Chú thích/tô sáng tương lai = thêm lớp ghi chú theo `(block_id/asset_id/range)` bên cạnh IR thay vì nhét vào parser. Vì vậy **mọi khối IR quan trọng nên có `id: NodeId` ổn định** (đánh số khi parse) ngay từ đầu.

### E3. Trait thay thế được: engine và renderer

- `PdfEngine` + `PdfDocument` (xem `03`, mục 3.7; hiện đặt trong `office-common`): đổi `hayro` ↔ `pdfium` ↔ engine khác bằng cờ Cargo (`pdf-hayro`) hoặc `PdfHandler::with_engine`. Core chỉ biết trait; đã có test với engine giả (`handler_accepts_alternate_engine`, `session_renders_with_fake_pdf_document_and_caches`).
- `FlowRenderer`: `HtmlFlowRenderer` (MVP) là một cài đặt; tương lai có thể thêm `RasterFlowRenderer` hoặc `DisplayListFlowRenderer` mà không đổi IR.
- `PagedRenderer`: trait nhận `&Slide` + tham số view → `Bitmap`. MVP chỉ có raster CPU; tương lai có GPU (wgpu/vello) hoặc xuất vector.
- `SheetViewport`: hàm thuần của `SheetDoc` + yêu cầu; tương lai có thể thêm renderer vẽ cả bảng ra bitmap (cho màn hình in/xuất PDF) mà vẫn dùng chung logic tính viewport.
- `DocSource`: `FdSource`, `BytesSource`, `FileSource`, tương lai `HttpRangeSource` (nếu bao giờ có) — handler không quan tâm.

### E4. Session + command layer dự phòng

- Mọi tương tác đi qua `Session::execute(Command) -> CommandResult`. MVP: `Open` (ở mức engine), `GoToPage`, `RenderViewport`, `SheetViewport`, `FlowHtml`, `Close`.
- Lệnh tương lai thêm vào enum khi làm: `Search { query }`, `ExtractText { range }`, `AddHighlight { node, range, color }`, `EditText { node, range, text }`, `SaveAs { target, format }`. Không tạo biến thể rỗng "để đó" gây code chết; chỉ cần **cấu trúc** đã sẵn sàng.
- Session tách khỏi FFI: cùng một API dùng cho `office-cli`, test, và sau này UI khác.
- **Đường ghi duy nhất** trong tương lai là `SaveAs` ghi ra nguồn mới do người dùng chọn; core không bao giờ mở nguồn gốc ở chế độ ghi.

### E5. Cờ Cargo và biên giới crate

- Cờ theo định dạng (`format-*`), theo engine (`pdf-hayro`, `pdf-pdfium`), theo tính năng tương lai (`search`, `edit` — chưa khai báo cho tới khi làm).
- `office-cli` render không cần Android → kiểm thử và phát triển nhanh trên CI/desktop; cũng là nền cho export PDF/PNG sau này.
- FFI tách riêng khỏi core → thêm nền tảng (desktop, iOS) chỉ là vỏ mới.

### E6. Facade FFI hạt lớn, ổn định

- Kotlin chỉ thấy `OfficeEngine` + các DTO phẳng; không thấy kiểu của IR, không thấy crate parser. Đổi cấu trúc bên trong không phá vỡ UI.
- Thêm tính năng = thêm phương thức vào facade (ví dụ `search(handle, query)`), không đổi các phương thức cũ.
- Phiên bản giao thức ngầm: `OfficeEngine::api_version() -> u32` để Kotlin kiểm tra tương thích khi nâng cấp độc lập hai phía.

## 4.2 Không làm (để tránh phức tạp không cần thiết)

- **Không nạp plugin động (`.so`) ở MVP**: cửa sau là cờ biên dịch + trait, không phải hệ thống plugin runtime (rủi ro bảo mật, kích thước, phức tạp đóng gói). Nếu sau này cần, registry đã đủ chỗ để cắm nguồn handler động.
- **Không hệ thống sự kiện/observer tổng quát**, không dependency injection framework, không hàng đợi message phức tạp.
- **Không lưu IR xuống đĩa ở MVP** (chỉ cache bitmap/ảnh trong bộ nhớ); khả năng serialize là để dành, bật khi đo thấy cần tăng tốc mở lại.
- **Không trừu tượng hóa "mọi thứ thành trait"**: chỉ những ranh giới có khả năng thay thế thật (định dạng, engine PDF, renderer, nguồn) mới có trait.

## 4.3 Danh sách kiểm tra khi mở rộng

**Thêm định dạng mới**
1. Tạo crate `office-<fmt>` phụ thuộc `office-ir`, `office-common`; viết `FormatHandler` + test fixtures.
2. Thêm cờ `format-<fmt>` và đăng ký trong registry ở `office-core`.
3. Nếu ra loại IR mới → thêm biến thể `DocumentBody` + renderer + view Kotlin + ADR.
4. Cập nhật `doc/01` (bảng định dạng), `doc/05` (thư viện), `doc/06` (lộ trình).

**Thêm engine/renderer mới**
1. Cài đặt trait tương ứng trong crate riêng; không sửa parser.
2. Chọn bằng cờ Cargo hoặc tham số cấu hình; so sánh ảnh golden giữa hai engine.
3. Ghi ADR + cập nhật bảng render (`doc/03`, mục 3.8).

**Thêm tính năng (tìm kiếm, chú thích, sửa, xuất PDF, in)**
1. Xác nhận nó không phá nguyên tắc "chỉ xem" (trừ khi người dùng chủ đích đổi sản phẩm); tính năng ghi phải qua `SaveAs`.
2. Thêm `Capability`, lệnh `Command`, phương thức facade, DTO; UI bật theo capability.
3. Tăng `schema_version` nếu IR đổi; thêm ADR.
