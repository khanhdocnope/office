# 05 — Thư viện dự kiến và giấy phép

> Mọi phiên bản ghi dưới đây là **tham khảo tại thời điểm 2026-12-26**, chưa được kiểm chứng lại trong repo này (chưa cài, chưa build). Trước khi thêm `Cargo.toml`/`build.gradle`, phải kiểm tra phiên bản và giấy phép thực tế của crate/artifact đó.

## 5.0 Giấy phép dự án

- Noffice phát hành theo **MIT** (xem `LICENSE` ở gốc repo, người giữ bản quyền `khanhdocnope`, năm 2026). Trong `Cargo.toml`: `license = "MIT"`; trong `package.json`/`build.gradle` của app: thông tin tương ứng; màn hình "Giấy phép mã nguồn mở" liệt kê giấy phép của mọi thư viện/font bên thứ ba.
- Vì dự án MIT, mọi thư viện/font phải tương thích MIT khi phân phối (xem 5.1). Khi thêm thư viện mới, cập nhật bảng ở mục 5.2/5.4 và giấy phép trong app.

## 5.1 Nguyên tắc chọn thư viện

- Giấy phép cho phép dùng trong app đóng/mã nguồn mở: ưu tiên **MIT / Apache-2.0 / BSD-2/3 / MPL-2.0 / OFL (font)**. **Không** dùng AGPL/GPL/SSPL trong sản phẩm.
- Ưu tiên Rust thuần, bảo trì tích cực, ít phụ thuộc C/C++. Thư viện native chỉ thêm khi thật sự cần và nằm sau cờ Cargo.
- Thư viện chỉ để đọc/ghi phần nhỏ phải đáng tin; phần còn thiếu tự viết bằng `quick-xml` còn hơn kéo cả engine nặng.
- Mỗi crate mới: ghi vào bảng dưới + kiểm tra license bằng `cargo deny`/`cargo about` **trên CI**.

## 5.2 Rust — nền tảng

| Thư viện | Dùng cho | Giấy phép (theo tài liệu crate) | Trạng thái |
|---|---|---|---|
| `serde`, `serde_json` | IR, DTO, golden JSON | MIT/Apache-2.0 | Chọn |
| `thiserror` | `OfficeError` trong core | MIT/Apache-2.0 | Chọn |
| `tracing` (+ subscriber ở CLI) | log gỡ lỗi, không gửi đi đâu | MIT | Chọn |
| `uniffi` | sinh binding Kotlin | MPL-2.0 | Chọn |
| `zip` (hoặc `zip` với feature ít phụ thuộc) | đọc OOXML/ODF | MIT | Chọn, bọc lớp giới hạn an toàn |
| `quick-xml` | đọc XML OOXML | MIT/Apache-2.0 | Chọn |
| `roxmltree` | đọc DOM nhỏ (rels, theme) | MIT/Apache-2.0 | Tùy chọn, chỉ cho file nhỏ |
| `calamine` | đọc giá trị XLSX/XLSM (và XLS/ODS sau này) | MIT | Chọn cho phần giá trị |
| `hayro` | engine PDF mặc định | MIT/Apache-2.0 | Chọn mặc định, **theo dõi vì còn non trẻ** |
| `pdfium-render` (+ PDFium prebuilt) | engine PDF dự phòng, độ trung thực cao | MIT (crate) / BSD-3-Clause (PDFium) | Tùy chọn, sau cờ `pdf-pdfium` |
| `tiny-skia` | raster hóa slide: path, fill, stroke, gradient, clip, blend | BSD-3-Clause | Chọn |
| `parley` **hoặc** `cosmic-text` (+ `rustybuzz`, `fontdb`, `swash` nếu cần) | bố cục và vẽ chữ (tiếng Việt, ngắt dòng) | MIT/Apache-2.0 (kiểm lại từng crate) | Chọn **một** bộ khi triển khai Paged renderer |
| `image` | giải mã PNG/JPEG/GIF/BMP/WebP cho ảnh nhúng | MIT/Apache-2.0 | Chọn (giới hạn kích thước ảnh giải nén) |
| `png` | mã hóa PNG cho golden test/CLI | MIT/Apache-2.0 | Chỉ dev/CLI |
| `memmap2` | (tùy chọn) đọc tệp lớn | MIT/Apache-2.0 | Cân nhắc; fd + seek có thể đủ |
| `memchr` | quét byte nhanh | MIT/Unlicense | Tùy chọn |
| `encoding_rs` | giải mã TXT/CSV không UTF-8 | Apache-2.0/MIT | Chọn khi làm TXT |
| `pulldown-cmark` | Markdown (chỉ tập con) | MIT | Tùy chọn, hoặc tự viết bộ tối giản |

Ghi chú:

- `office-ir` chỉ phụ thuộc `serde` (và có thể `serde_json` ở dev-dependencies).
- **`panic = "abort"` vs `catch_unwind`**: nếu dùng `catch_unwind` ở biên FFI thì profile release của crate FFI phải giữ `panic = "unwind"`; nếu chọn abort thì phải tin vào việc không có panic (khó với parser). Đề xuất: `unwind` + `catch_unwind` ở `office-ffi`, và giảm panic bằng test/fuzz. Chốt khi dựng CI.
- `hayro`: tại 12/2026 phiên bản khoảng 0.8–0.10, API còn thay đổi, chưa hỗ trợ PDF mã hóa, một số giới hạn về nhóm trong suốt/knockout, font không nhúng. Cần kiểm chứng lại trước khi dùng và ghim phiên bản chính xác trong `Cargo.lock`.

## 5.3 Rust — đã cân nhắc và loại (hoặc để sau)

| Thư viện | Lý do không dùng ở MVP |
|---|---|
| MuPDF (`mupdf` crate/bindings) | AGPL-3.0 (hoặc thương mại) — vi phạm quy tắc giấy phép |
| Poppler, LibreOffice (UNO/headless) | GPL/MPL phức tạp, engine C++ khổng lồ, không hợp app điện thoại |
| `docx-rs`, `doc-rs` | Thiên về tạo/ghi DOCX; phần đọc không đủ cho nhu cầu hoặc kéo theo mô hình nặng. Tự đọc `document.xml` bằng `quick-xml` cho kiểm soát tốt hơn |
| `umya-spreadsheet` | Đọc/ghi XLSX đầy đủ nhưng nạp toàn bộ (eager), chậm với tệp lớn; `calamine` + XML thô nhẹ hơn |
| `rust_xlsxwriter` | Chỉ ghi, không dùng để xem |
| `office_oxide` và các crate "all-in-one" mới | Chưa đủ chín/kiểm chứng; rủi ro phụ thuộc; có thể đánh giá lại sau |
| `markitdown`/chuyển sang Markdown | Mất định dạng, không cần |
| `slint` / `dioxus` / `egui` + `android-activity` | UI thuần Rust: để mở (ADR-001), không dùng ở MVP |
| `pdf-extract`, `lopdf` | Trích xuất văn bản/đọc cấu trúc PDF ở mức thấp; chỉ cân nhắc cho tính năng tìm kiếm sau này |
| `wgpu` / `vello` | GPU cho render; chưa cần, thêm phức tạp |
| `printpdf`, `krilla` | Ghi PDF; chỉ cần nếu sau này làm "xuất PDF" |
| `cfb` (OLE2) | Đọc DOC/XLS/PPT cũ; để giai đoạn sau |
| `libreoffice-convert` / binary ngoài | Không ship được trong app điện thoại |

## 5.4 Android (Kotlin)

| Thành phần | Dùng cho | Giấy phép | Ghi chú |
|---|---|---|---|
| Kotlin + Jetpack Compose (BOM) | UI | Apache-2.0 | Bản ổn định mới nhất lúc triển khai |
| AndroidX Activity, Lifecycle, Core | vòng đời, Intent | Apache-2.0 | |
| `kotlinx.coroutines` | gọi Rust ngoài luồng chính | Apache-2.0 | |
| `androidx.webkit` (WebViewAssetLoader, WebViewCompat) | phục vụ ảnh nội bộ cho FlowView | Apache-2.0 | |
| AndroidX DocumentFile / SAF | nhận URI | Apache-2.0 | Không cần thư viện ngoài |
| UniFFI Kotlin runtime (`uniffi` artifact do UniFFI sinh/tải) | cầu nối JNA | MPL-2.0 | Kéo theo JNA; theo dõi kích thước APK, cân nhắc R8 |
| Compose Material3 | thành phần UI | Apache-2.0 | Không dùng thư viện icon ngoài |

- Không thêm: thư viện PDF Android bên thứ ba, thư viện mạng (OkHttp/Retrofit), analytics, ads, Glide/Coil (ảnh do Rust cấp), Room (chỉ cần lưu vài URI bằng `DataStore`/`SharedPreferences`).
- Launcher icon: tự vẽ hoặc lấy từ bộ mã nguồn mở có giấy phép rõ ràng.

## 5.5 Font đóng gói

- Font hệ thống Android có thể thiếu font thay thế cho tài liệu (Calibri, Cambria, Arial, …). Đóng gói thêm font tương thích số đo: **Carlito** (tương thích Calibri), **Caladea** (tương thích Cambria) — giấy phép OFL 1.1; cân nhắc thêm **Liberation Sans/Serif** hoặc **Noto Sans** (OFL) cho tiếng Việt.
- Chỉ đóng gói font có giấy phép cho phép nhúng và phân phối lại; ghi nguồn + giấy phép vào `assets/fonts/LICENSE*`. Không trích xuất font từ hệ thống để phân phối.
- Font nhúng trong tài liệu (DOCX/PPTX): dùng nếu định dạng cho phép và việc nhúng hợp lệ; còn lại dùng font thay thế + cảnh báo `FontSubstituted`.

## 5.6 Công cụ build/CI (không chạy trên điện thoại)

- Rust stable (MSRV chốt khi triển khai; `hayro` tại 12/2026 có thể yêu cầu Rust mới), target `aarch64-linux-android`, `armv7-linux-androideabi` (tùy chọn), `x86_64-linux-android`.
- `cargo-ndk` + Android NDK (bản LTS tại thời điểm làm), Gradle + Android SDK; `cargo-fuzz` cho CI theo lịch; `cargo-deny` cho giấy phép/lỗ hổng.
- Chỉ cài đặt và chạy trên CI hoặc máy phát triển, **không** trên điện thoại (xem `AGENTS.md`).
