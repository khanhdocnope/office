# 05 — Thư viện dự kiến và giấy phép

> Các phiên bản ghi "đã ghim" dưới đây đã được khai báo trong `Cargo.toml` / `android/app/build.gradle.kts` từ GĐ 1 (2026-12-26) và được kiểm chứng phiên bản/giấy phép qua metadata crates.io / Google Maven / Maven Central. **Chưa build thử trên máy** (máy phát triển là điện thoại); lần build đầu tiên chạy trên GitHub Actions. Khi thêm thư viện mới, cập nhật bảng này trước.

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
| `tracing` (+ subscriber ở CLI) | log gỡ lỗi, không gửi đi đâu | MIT | Chưa thêm (để sau khi cần gỡ lỗi) |
| `jni` 0.21 | cầu nối JNI viết tay giữa Kotlin và Rust (thay `uniffi`) | MIT/Apache-2.0 | **Đã ghim** (ADR-010) |
| `zip` 2.2 (`default-features = false`, feature `deflate`) | đọc OOXML/ODF | MIT | **Đã ghim**, bọc lớp giới hạn an toàn trong `office-common` |
| `roxmltree` 0.20 | đọc DOM OOXML/XLSX (rels, styles, sheet…) | MIT/Apache-2.0 | **Đã ghim**; từ chối DTD/ENTITY, giới hạn `nodes_limit` |
| `quick-xml` | đọc XML OOXML dạng streaming | MIT/Apache-2.0 | Dự phòng khi tài liệu XML lớn; GĐ 1–4 dùng `roxmltree` |
| `serde` 1 + `serde_json` 1 | DTO JSON qua FFI, golden JSON | MIT/Apache-2.0 | **Đã ghim** (chỉ dùng ở `office-core`/`office-ffi`/`office-cli`/`office-render`) |
| `calamine` 0.26 | đọc giá trị XLSX/XLSM | MIT | **Đã ghim** (dùng từ GĐ 3) |
| `hayro` 0.10.0 (+ `hayro-interpret`, `hayro-syntax`, `hayro-cmap`, `kurbo`, `vello_cpu`/`peniko` kéo theo) | engine PDF mặc định | Apache-2.0/MIT (đã kiểm tra metadata crates.io của `hayro`, `hayro-syntax`, `hayro-interpret`, `vello_cpu`) | **Đã dùng từ GĐ 2** (cờ `pdf-hayro`), **theo dõi vì còn non trẻ**; MSRV 1.92; bật mặc định `embed-fonts`/`embed-cmaps` (font thay thế cho 14 font chuẩn + 61 CMap nhúng sẵn, giấy phép permissive theo tài liệu crate) |
| `pdfium-render` (+ PDFium prebuilt) | engine PDF dự phòng, độ trung thực cao | MIT (crate) / BSD-3-Clause (PDFium) | Tùy chọn, sau cờ `pdf-pdfium` |
| `tiny-skia` 0.11 | raster hóa slide: path, fill, stroke, gradient, clip, blend | BSD-3-Clause | **Đã ghim** (dùng từ GĐ 5) |
| `fontdue` 0.9 | raster hóa chữ (tiếng Việt, ngắt dòng, dùng font hệ thống/đóng gói) | MIT/Apache-2.0/Zlib | **Đã ghim** (dùng từ GĐ 5); bố cục phức tạp hơn có thể chuyển sang `parley`/`cosmic-text` sau |
| `parley` **hoặc** `cosmic-text` (+ `rustybuzz`, `fontdb`, `swash` nếu cần) | bố cục chữ nâng cao (shaping, kerning) | MIT/Apache-2.0 (kiểm lại từng crate) | Để sau; GĐ 5 bắt đầu bằng `fontdue` |
| `image` 0.25 (feature `png`, `jpeg`, `gif`, `bmp`, `webp`) | giải mã ảnh nhúng | MIT/Apache-2.0 | **Đã ghim** (giới hạn kích thước ảnh giải nén) |
| `png` 0.17 | mã hóa PNG cho golden test/CLI | MIT/Apache-2.0 | **Đã ghim** (chỉ CLI) |
| `memmap2` | (tùy chọn) đọc tệp lớn | MIT/Apache-2.0 | Cân nhắc; chưa cần vì đã sao chép vào cache |
| `memchr` | quét byte nhanh | MIT/Unlicense | Tùy chọn |
| `encoding_rs` | giải mã TXT/CSV không UTF-8 (CP1258, …) | Apache-2.0/MIT | Chưa thêm; GĐ 1 tự giải mã UTF-8/UTF-16 BOM, thay ký tự lỗi |
| `pulldown-cmark` | Markdown (chỉ tập con) | MIT | Chưa thêm; GĐ 1 tự viết bộ Markdown tối giản |

Ghi chú:

- `office-ir` hiện **không phụ thuộc crate ngoài** (IR thuần); `serde` chỉ dùng ở `office-render`/`office-core`/`office-ffi`/`office-cli` cho DTO.
- **`panic = "abort"` vs `catch_unwind`**: **đã chốt** profile release dùng `panic = "unwind"` + `catch_unwind` ở `office-ffi` (và `catch` trong Kotlin cho `Throwable`), giảm panic bằng test/fuzz. `Cargo.toml` gốc ghi rõ `panic = "unwind"`.
- `hayro`: ghim 0.10.0; API còn thay đổi giữa các bản, Noffice không nhập mật khẩu nên PDF mã hóa báo `Encrypted`, một số giới hạn về nhóm trong suốt/knockout, font không nhúng. `Cargo.lock` (sinh lần đầu trên CI) sẽ ghim phiên bản phụ thuộc chính xác; kiểm chứng lại khi nâng cấp. Fixture/ảnh golden PDF do dự án tự sinh (`tests/fixtures/pdf/make_fixtures.py`, `tests/golden/pdf/`) — không dùng tài liệu bên thứ ba.
- `uniffi` (MPL-2.0) đã cân nhắc và **không dùng** ở GĐ 1 để tránh phức tạp sinh binding/JNA trên CI; xem ADR-010.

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
| Compose Material3 | thành phần UI | Apache-2.0 | Không dùng thư viện icon ngoài |
| Không có runtime FFI bên thứ ba | cầu nối JNI do Rust (`jni` crate) + Kotlin `object NativeBridge` | — | Nhẹ hơn UniFFI/JNA (ADR-010) |

Phiên bản Android đã ghim trong `android/` (GĐ 1): AGP 8.7.3, Kotlin 2.1.0 + Compose compiler plugin 2.1.0, Gradle 8.10.2 (cài trên CI, không commit wrapper jar), Compose BOM 2024.12.01, Material3, activity-compose 1.9.3, core-ktx 1.15.0, lifecycle 2.8.7, webkit 1.12.1, coroutines-android 1.9.0; JDK 17; compileSdk/targetSdk 35, minSdk 26; NDK 27.2.12479018; build-tools 35.0.0. ABI: `arm64-v8a`, `x86_64`.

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
