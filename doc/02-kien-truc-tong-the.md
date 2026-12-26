# 02 — Kiến trúc tổng thể

## 2.1 Quyết định kiến trúc cốt lõi: Rust core + vỏ Kotlin mỏng

**Chọn: lai (hybrid).** Toàn bộ logic nằm trong Rust (`office-*`), giao diện là app Android Kotlin + Jetpack Compose mỏng, gọi Rust qua **UniFFI**.

Lý do:

- Rust làm những việc Rust giỏi: đọc định dạng nhị phân/XML, kiểm soát bộ nhớ, render ảnh, chịu được đầu vào độc hại. Viết bằng Rust thuần (không engine C++) giúp build gọn và tránh ràng buộc giấy phép GPL/AGPL.
- Phần UI cần tích hợp sâu với Android: SAF (`ACTION_OPEN_DOCUMENT`), `Intent` "Mở bằng", vòng đời Activity, WebView, lưới cuộn ảo hóa, cử chỉ zoom, accessibility. Compose làm việc này nhanh và ổn định hơn các framework UI thuần Rust.
- "Cửa sau": Kotlin **không** chứa logic nghiệp vụ. Nếu sau này muốn UI thuần Rust (Slint/Dioxus/egui + `android-activity`) hoặc iOS, chỉ cần viết vỏ mới gọi cùng facade `OfficeEngine`.

Các phương án đã cân nhắc:

| Phương án | Ưu | Nhược | Kết luận |
|---|---|---|---|
| **Kotlin/Compose + Rust core (UniFFI)** | SAF/Intent/WebView có sẵn; Rust giữ logic; hệ sinh thái chín | Hai ngôn ngữ, cần sinh binding | **Chọn** |
| UI thuần Rust (Slint / Dioxus / egui + android-activity) | Một ngôn ngữ | Tích hợp SAF/Intent/IME/accessibility/WebView còn giày dép; APK lớn hơn; ít ví dụ sản xuất | Để mở, không loại vĩnh viễn |
| Flutter/React Native + Rust | UI nhanh | Thêm runtime nặng, trái tinh thần "gọn, Rust" | Loại |
| WebView + WASM | Đa nền tảng | Hiệu năng/kích thước tệ, khó xử lý PDF lớn | Loại |

## 2.2 Sơ đồ phân lớp

```
┌───────────────────────────── Android app (Kotlin/Compose) ─────────────────────────────┐
│  MainActivity (ACTION_VIEW / OPEN_DOCUMENT)   DocumentScreen   RecentScreen             │
│  ─ PdfView (bitmap cuộn, zoom)  ─ SlideView (bitmap)  ─ SheetView (lưới ảo hóa)         │
│  ─ FlowView (WebView: HTML do Rust sinh)        ─ ErrorView / UnsupportedView            │
│  SAF → ParcelFileDescriptor (dup) → fd; hiển thị bitmap; gọi coroutine IO/Default        │
└───────────────────────────────────────────┬──────────────────────────────────────────────┘
                                            │  UniFFI (Kotlin sinh tự động)
┌───────────────────────────────────────────▼──────────────────────────────────────────────┐
│ office-ffi — facade OfficeEngine                                                          │
│  open(fd, len, hint) / close / info / render_page / flow_html / sheet_viewport / cancel   │
│  chặn panic (catch_unwind), bọc lỗi, đổi handle ↔ session, đệm bitmap zero-copy           │
└───────────────────────────────────────────┬──────────────────────────────────────────────┘
┌───────────────────────────────────────────▼──────────────────────────────────────────────┐
│ office-core — điều phối                                                                    │
│  FormatRegistry (probe → handler) · Session · Limits · Capabilities · Warnings · Cache     │
│  Command layer (chỉ Open/Close/Navigate ở MVP; chỗ gắn lệnh tương lai)                    │
└───────┬───────────────────────┬───────────────────────┬───────────────────────┬──────────┘
        │                       │                       │                       │
┌───────▼───────┐       ┌───────▼────────┐      ┌───────▼────────┐      ┌───────▼─────────┐
│ office-docx   │       │ office-xlsx    │      │ office-pptx    │      │ office-pdf      │
│ office-txt    │       │ (calamine+XML) │      │ (OOXML + bố cục)│     │ PdfEngine trait │
│  → Flow IR    │       │  → Sheet IR    │      │  → Paged IR    │      │  hayro | pdfium │
└───────┬───────┘       └───────┬────────┘      └───────┬────────┘      └───────┬─────────┘
        └───────────────┬───────┴───────────────────────┘                       │
                ┌───────▼────────┐   ┌──────────────────────┐   ┌───────────────▼─────────┐
                │ office-ir      │   │ office-render        │   │ office-html (Flow→HTML) │
                │ Flow/Paged/    │   │ paged raster (skia +  │   │ office-sheet (viewport) │
                │ Sheet/PdfRef    │   │ text shaping)        │   │                         │
                └────────────────┘   └──────────────────────┘   └─────────────────────────┘
        office-common: DocSource (fd/bytes/file), Limits, OfficeError, mã hóa base64/URI, nén an toàn
        office-cli (không ship APK): render tài liệu ra PNG/HTML để kiểm thử và soi lỗi trên desktop
```

Quy tắc phụ thuộc (không được vi phạm):

- `office-ir` không phụ thuộc crate nào khác trong workspace (chỉ `serde` và kiểu dữ liệu thuần).
- Các crate định dạng chỉ phụ thuộc `office-ir`, `office-common`; **không** phụ thuộc `office-render` hay `office-core`.
- `office-core` phụ thuộc handler + renderer qua trait; `office-ffi` chỉ phụ thuộc `office-core` (và kiểu dữ liệu công khai).
- Không crate nào phụ thuộc ngược lên lớp UI.

## 2.3 Thành phần

### 2.3.1 Vỏ Android (Kotlin, mỏng)

- **Nhận tệp**: `ACTION_VIEW` (mở từ app khác), `ACTION_OPEN_DOCUMENT` (trình chọn tệp), chia sẻ `ACTION_SEND` với `stream`. Lấy `ParcelFileDescriptor`, `dup()` fd, chuyển cho Rust. Không sao chép toàn bộ tệp trừ khi nguồn không seek được.
- **Màn hình**: `RecentScreen` (tùy chọn, lưu URI + trang cuối), `DocumentScreen` (chọn view theo `DocumentKind` trả về từ Rust), `ErrorView`.
- **View**:
  - `PdfView` và `SlideView`: hiển thị bitmap RGBA do Rust trả về (Android `Bitmap` bọc bộ nhớ hoặc copy một lần); xử lý cử chỉ zoom/pan/cuộn; yêu cầu trang theo vùng nhìn thấy.
  - `SheetView`: `LazyLayout`/cuộn ảo hóa, hỏi Rust theo cửa sổ ô đang nhìn thấy, vẽ chữ/số theo style Rust trả về.
  - `FlowView`: WebView chỉ đọc, nạp HTML/CSS do Rust sinh (xem 2.6).
- **Kiểm soát**: hủy yêu cầu render khi người dùng cuộn đi hoặc đóng tài liệu; gọi Rust trên `Dispatchers.Default`; không giữ tham chiếu Bitmap quá lớn.
- **Không có logic** định dạng, bố cục, định dạng số, fallback nội dung trong Kotlin.

### 2.3.2 `office-ffi`

- Sinh binding Kotlin bằng **UniFFI** (proc-macro `#[uniffi::export]`). Một đối tượng `OfficeEngine` (hoặc `DocumentHandle`) là toàn bộ bề mặt công khai.
- Phương thức thô, hạt lớn (coarse-grained): mỗi lời gọi làm trọn một việc (ví dụ `render_page(handle, page, scale, tile)`), tránh hàng nghìn lời gọi FFI nhỏ.
- Bọc mọi lời gọi trong `catch_unwind`; panic → `OfficeError::Internal` (không bao giờ làm sập tiến trình).
- Bàn giao bitmap: trả `Vec<u8>` RGBA kèm `width/height/stride`, hoặc con trỏ + destructor để tránh copy (chốt khi triển khai; bắt đầu bằng copy cho đơn giản).
- Truyền fd: nhận `i32` fd đã `dup`, tự đóng khi session kết thúc; hoặc nhận đường dẫn tới bản sao trong cache nếu nguồn không seek được.
- Không expose kiểu nội bộ của IR ra Kotlin; Kotlin chỉ thấy DTO phẳng (`DocumentInfo`, `PageInfo`, `CellDto`, `ViewportDto`, `OfficeError`).

### 2.3.3 `office-core`

- **`FormatRegistry`**: danh sách handler được biên dịch theo cờ Cargo, sắp theo độ ưu tiên; `probe(source) -> Option<FormatId>` dựa trên magic bytes trước, đuôi tệp/MIME chỉ là gợi ý.
- **`Session`**: một tài liệu đang mở: nguồn, `DocumentIr`, `Capabilities`, `Limits`, `CancellationToken`s, bộ đệm trang/bitmap nhỏ (LRU theo ngân sách byte). Không có trạng thái toàn cục dùng chung giữa các session.
- **`Limits`**: cấu hình giới hạn cho từng loại tài liệu (kích thước tệp, tổng byte giải nén, số mục zip, độ sâu XML, số trang/slide/ô tối đa, thời gian mở, thời gian render một trang). Là một phần của API, không phải hằng số rải rác.
- **Command layer**: enum `Command { Open, Close, GoToPage, RenderViewport, ... }` xử lý tuần tự trên một session. Ở MVP chỉ có các lệnh xem; lệnh tương lai (`Search`, `Annotate`, `Edit`, `SaveAs`) được thêm vào enum khi triển khai, không có nhánh code chết.

### 2.3.4 Các crate định dạng

Mỗi crate: một `FormatHandler` + bộ đọc + bộ chuyển sang IR. Không crate nào biết gì về Android. Bảng crate và thư viện: xem [03-mo-hinh-du-lieu-va-render.md](03-mo-hinh-du-lieu-va-render.md) và [05-thu-vien-va-giay-phep.md](05-thu-vien-va-giay-phep.md).

### 2.3.5 `office-render` và `office-cli`

- `office-render`: renderer cho `Paged` (hình khối + chữ → bitmap), `Sheet` (truy vấn viewport), `Flow` (IR → HTML/CSS + tài nguyên ảnh).
- `office-cli`: công cụ dòng lệnh desktop (`office-cli info file.docx`, `office-cli render --page 1 -o out.png`, `office-cli html file.docx`). Dùng để phát triển, chụp ảnh golden trên CI, tái hiện lỗi mà không cần dựng APK. Không nằm trong APK.

## 2.4 Luồng dữ liệu

### Mở tài liệu

```
Người dùng chạm tệp / "Mở bằng"
  → Activity nhận Intent → lấy fd (dup) + kích thước nếu có
  → OfficeEngine.open(fd, len_hint, tên_gợi_ý)            [coroutine IO/Default]
      1. DocSource: bọc fd thành Read + Seek, có bộ đếm byte đã đọc
      2. FormatRegistry.probe(nguồn): đọc tối đa N KB đầu → FormatId (không tin đuôi tệp)
      3. handler.open(DocSource, Limits, CancellationToken) → DocumentIr
           • lỗi mềm (đối tượng lạ, font thiếu, …) → Warnings
           • lỗi cứng → OfficeError
      4. Session tạo handle ổn định (u64) + Capabilities
  → Kotlin nhận DocumentInfo { kind, pages/sheets/slides, title, capabilities, warnings }
  → DocumentScreen chọn PdfView / SlideView / SheetView / FlowView
```

### Yêu cầu hiển thị

- **View theo trang** (PDF, slide): `render_page(handle, index, scale, rect_tile?, cancel) -> BitmapDto`. Rust kiểm tra cache byte; nếu thiếu thì render (có thể chia ô cho trang lớn), lưu cache, trả ảnh. Kotlin vẽ lên `Canvas`, chỉ yêu cầu các trang lân cận vùng nhìn thấy.
- **Bảng tính**: `sheet_viewport(handle, sheet, rows: Range, cols: Range, dpr) -> ViewportDto` (kích thước cột/dòng, ô có style + chuỗi hiển thị, ô gộp giao với vùng). Gọi lại mỗi khi cửa sổ nhìn thấy đổi; Rust tính từ mô hình trong bộ nhớ, rất nhẹ.
- **Flow**: `flow_html(handle) -> HtmlDocDto { html, css, tài nguyên ảnh (id, mime, byte) hoặc URL cục bộ }`. Kotlin nạp vào WebView qua bộ chặn yêu cầu nội bộ (xem 2.6).

### Đóng tài liệu

`close(handle)` → hủy mọi tác vụ đang chạy của session, giải phóng nguồn, giải phóng cache. Gọi trong `DisposableEffect`/`onDestroy`.

## 2.5 Mô hình lỗi

```rust
pub enum OfficeError {
    Unsupported { format_hint: Option<String> }, // không có handler / probe thất bại
    Encrypted,                                   // tệp có mật khẩu (chưa hỗ trợ mở)
    Corrupted { detail: String },                // cấu trúc hỏng, thiếu bộ phận bắt buộc
    TooLarge { limit: u64 },                     // vượt giới hạn kích thước/ô/trang
    LimitExceeded { what: String },              // vượt giới hạn an toàn (giải nén, đệ quy, thời gian)
    Cancelled,
    Io(String),
    Internal(String),                            // lỗi không lường trước, gồm panic đã chặn
}
```

- Kotlin ánh xạ mỗi biến thể thành một thông báo tiếng Việt thân thiện + hành động (thử lại, chọn tệp khác, sao chép chi tiết).
- **Cảnh báo không phải lỗi**: `Warning { code, message, location? }` (ví dụ `FontSubstituted`, `UnsupportedObject`, `TruncatedContent`). UI hiện biểu tượng nhỏ "xem ở chế độ đơn giản hóa" kèm danh sách cảnh báo, không chặn việc xem.
- Lỗi một trang/slide không làm hỏng cả tài liệu: trả bitmap trang lỗi có thông báo, các trang khác vẫn xem được.

## 2.6 Bảo mật lớp hiển thị (WebView cho Flow)

WebView chỉ render HTML **do Rust sinh ra từ IR**, không render HTML lấy từ tệp:

- `javaScriptEnabled = false`; không thêm JS bridge; chặn mọi điều hướng (`shouldOverrideUrlLoading` → chặn, trừ URL nội bộ đã cho phép).
- Không bật `allowFileAccess`/`allowContentAccess`; ảnh được phục vụ qua `shouldInterceptRequest` với một scheme riêng (`https://noffice.invalid/asset/<id>`) ánh xạ tới bộ nhớ hoặc tệp cache nội bộ do Rust cấp.
- CSP trong HTML: `default-src 'none'; img-src https://noffice.invalid; style-src 'unsafe-inline'` (CSS do Rust sinh, không chứa nội dung tệp chưa kiểm soát ngoài giá trị đã escape).
- Mọi chuỗi từ tệp được escape HTML; URL trong tệp (hyperlink) chỉ hiển thị dưới dạng văn bản, không tự mở (có thể mở bằng ý định người dùng ở giai đoạn sau).
- Không dùng `loadDataWithBaseURL` với nội dung lớn; dùng luồng tài nguyên qua bộ chặn để tránh giới hạn kích thước URL.

## 2.7 Luồng, bộ nhớ, hiệu năng

- **Mô hình luồng**: mỗi session sử dụng tối đa một tác vụ nặng tại một thời điểm (open hoặc render) trên luồng worker; các yêu cầu render bị hủy khi có yêu cầu mới cho cùng vùng. Bảng tính chỉ đọc mô hình nên trả lời ngay.
- **Tải lười**: PDF không nạp toàn bộ trang vào bộ nhớ; XLSX đọc trang tính khi được chọn (nếu thư viện cho phép), không dựng toàn bộ lưới; PPTX chỉ dựng và render slide được yêu cầu nếu bộ đọc tổ chức được theo slide.
- **Ngân sách bộ nhớ**: cache bitmap có giới hạn byte (ví dụ 64–128 MB, chốt khi đo); trang quá lớn được render theo ô (tile). Bitmap dùng `ARGB_8888`/RGBA; cân nhắc RGB_565 cho trang chỉ có nội dung đen trắng nếu đo thấy cần.
- **Hủy**: mọi tác vụ dài nhận `CancellationToken` (AtomicBool + kiểm tra định kỳ trong vòng lặp giải nén/parse/render).
- **Kích thước APK**: profile release LTO, `panic=abort` ở crate FFI (nhưng vẫn `catch_unwind` ở biên nếu dùng unwind — chọn một chiến lược và ghi rõ), `strip`, cắt ABI theo `abiFilters`, `opt-level = "s"` cho crate không nhạy cảm hiệu năng.

## 2.8 Cấu trúc workspace dự kiến (khi bắt đầu viết code)

```
office/
├─ AGENTS.md
├─ doc/                         # tài liệu thiết kế (bây giờ)
├─ Cargo.toml                   # workspace
├─ crates/
│  ├─ office-ir/                # IR thuần + serde, schema_version
│  ├─ office-common/            # DocSource, Limits, OfficeError, nén an toàn, tiện ích
│  ├─ office-docx/  office-txt/           # handler → Flow IR
│  ├─ office-xlsx/               # handler → Sheet IR
│  ├─ office-pptx/               # handler → Paged IR
│  ├─ office-pdf/               # PdfEngine trait + hayro (+ pdfium feature)
│  ├─ office-render/            # raster Paged, HTML Flow, viewport Sheet, cache
│  ├─ office-core/              # registry, session, command
│  ├─ office-ffi/               # UniFFI cdylib
│  └─ office-cli/               # công cụ desktop, không vào APK
├─ android/                     # project Gradle: app/ (Kotlin + Compose)
├─ tests/fixtures/              # tệp mẫu + giấy phép, ảnh golden (do CI sinh)
└─ .github/workflows/           # CI: cargo fmt/clippy/test, build .so, Gradle assembleDebug, golden
```
