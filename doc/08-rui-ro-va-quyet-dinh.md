# 08 — Nhật ký quyết định, rủi ro và câu hỏi còn mở

## 8.1 Nhật ký quyết định kiến trúc (ADR)

Mỗi quyết định ghi theo mẫu: bối cảnh → quyết định → hệ quả. Khi đổi quyết định, **không xóa** mục cũ; thêm mục mới ghi "thay thế ADR-xxx".

### ADR-001 — Rust core + vỏ Kotlin/Compose mỏng (2026-12-26)
- **Bối cảnh**: yêu cầu "dùng Rust làm app" trên Android, chỉ xem, gọn, có cửa sau nâng cấp.
- **Quyết định**: toàn bộ logic (nhận dạng, đọc, IR, bố cục, render, giới hạn) viết bằng Rust; giao diện là Kotlin + Jetpack Compose mỏng gọi qua cầu nối FFI (cơ chế cụ thể chốt ở ADR-010: JNI viết tay).
- **Hệ quả**: hai ngôn ngữ và một lớp sinh binding; UI gọi facade `OfficeEngine` hạt lớn. Đổi sang UI thuần Rust sau này = viết vỏ mới, không đổi core.

### ADR-002 — Bốn loại IR, bốn chiến lược render (2026-12-26)
- **Bối cảnh**: DOCX/PPTX/XLSX/PDF có bản chất khác nhau; ép chung một mô hình trang sẽ rất tốn công.
- **Quyết định**: `Flow` (DOCX/TXT/MD → HTML trong WebView), `Paged` (PPTX → bitmap), `Sheet` (XLSX/CSV → viewport + lưới Compose), `Pdf` (tham chiếu tới engine PDF → bitmap). Tất cả nằm trong `DocumentIr` có `schema_version`.
- **Hệ quả**: mỗi định dạng làm đúng thế mạnh của nó; UI có bốn view tương ứng. Thêm renderer/engine mới không đổi parser.

### ADR-003 — Flow render bằng WebView chỉ đọc, HTML do Rust sinh (2026-12-26)
- **Bối cảnh**: tự viết bố cục văn bản dài + bảng + chọn chữ bằng Rust/`tiny-skia` là khối lượng lớn cho MVP.
- **Quyết định**: Rust sinh HTML5/CSS từ `FlowDoc`; WebView tắt JavaScript, không truy cập file, CSP chặt, ảnh phục vụ qua `shouldInterceptRequest`.
- **Hệ quả**: nhanh, chất lượng hiển thị tốt, có sẵn chọn/copy. Đánh đổi: thêm bộ nhớ WebView, phải giữ bảo mật nghiêm ngặt. Có thể thay bằng `FlowRenderer` khác sau này.

### ADR-004 — PDF: `hayro` mặc định, `pdfium-render` là engine dự phòng sau trait (2026-12-26)
- **Bối cảnh**: cần PDF trung thực, không dính giấy phép AGPL/GPL; `hayro` thuần Rust nhưng còn non trẻ (12/2026), chưa hỗ trợ PDF mã hóa.
- **Quyết định**: định nghĩa trait `PdfEngine`; cài đặt mặc định dùng `hayro`; `pdfium-render` sau cờ Cargo `pdf-pdfium` để thay thế hoặc làm fallback.
- **Hệ quả**: APK mặc định gọn, thuần Rust; nếu chất lượng chưa đủ thì bật pdfium mà không sửa core. Gate B (sau GĐ 2) quyết định lại dựa trên ảnh golden thực tế.

### ADR-005 — XLSX: `calamine` cho giá trị + đọc XML thô cho style/bố cục (2026-12-26)
- **Bối cảnh**: `calamine` nhanh, đọc tốt giá trị/định dạng nhưng thiếu style đầy đủ, merge, kích thước cột/dòng; `umya-spreadsheet` nạp toàn bộ và chậm với tệp lớn.
- **Quyết định**: `calamine` cho giá trị/chuỗi hiển thị; bổ sung `quick-xml` cho các phần còn thiếu; không đánh giá công thức (dùng giá trị cache).
- **Hệ quả**: kiểm soát bộ nhớ theo trang tính; thêm công việc đọc XML nhưng chấp nhận được. Có thể đánh giá lại crate khác khi cần.

### ADR-006 — Không dùng thư viện AGPL/GPL/SSPL; không engine C++ trong bản mặc định (2026-12-26)
- **Bối cảnh**: MuPDF (AGPL), Poppler/LibreOffice (GPL/MPL phức tạp) cho chất lượng cao nhưng giấy phép và kích thước không phù hợp.
- **Quyết định**: chỉ dùng MIT/Apache/BSD/MPL/OFL; PDFium chỉ là tùy chọn sau cờ (BSD-3).
- **Hệ quả**: an toàn pháp lý, APK nhỏ; đổi lại phải tự làm nhiều phần và chấp nhận độ trung thực thấp hơn ở một số tài liệu phức tạp.

### ADR-007 — MVP chưa hỗ trợ định dạng nhị phân cũ (DOC/XLS/PPT) và ODF (2026-12-26)
- **Bối cảnh**: DOC/XLS/PPT cần bộ đọc CFB/OLE2 riêng, công sức lớn; phần lớn tệp mới là OOXML/PDF.
- **Quyết định**: hoãn sang giai đoạn sau, chỉ thêm nếu có nhu cầu thật; kiến trúc handler cho phép cắm thêm.
- **Hệ quả**: MVP gọn hơn; người dùng có tệp cũ sẽ thấy "Chưa hỗ trợ định dạng này".

### ADR-008 — "Cửa sau" bằng trait/IR/cờ Cargo, không plugin động (2026-12-26)
- **Bối cảnh**: cần nâng cấp về sau nhưng không muốn phức tạp hóa MVP.
- **Quyết định**: sáu điểm mở rộng E1–E6 trong `doc/04`; cấm nạp plugin `.so` động ở MVP.
- **Hệ quả**: chi phí ban đầu thấp, an toàn hơn; muốn plugin động sau này phải làm thêm hệ thống riêng.

### ADR-009 — Tên Noffice, giấy phép MIT, repo GitHub + GitHub Actions, mỗi thay đổi 1 commit (2026-12-26)
- **Bối cảnh**: người dùng chốt tên app, giấy phép, nơi lưu mã và nơi build.
- **Quyết định**:
  - Tên app **Noffice**; package dự kiến `com.khanhdocnope.noffice`; giấy phép **MIT** (file `LICENSE`, giữ bản quyền `khanhdocnope`).
  - Kho mã `origin` = <https://github.com/khanhdocnope/office>, nhánh chính `main`; đổi toàn bộ tên tạm trong tài liệu thành **Noffice**.
  - Build/test trên **GitHub Actions** (`.github/workflows/ci.yml`): job `docs` luôn chạy; job `rust` và `android` tự bật khi có `Cargo.toml`/`android/settings.gradle.kts` (điều kiện thứ hai cập nhật bởi ADR-010); APK debug tải từ artifact.
  - **Mỗi thay đổi/nâng cấp = đúng 1 commit** (Conventional Commits), tự chứa, đẩy lên `origin main`; không gộp thay đổi không liên quan, không tách một thay đổi logic ra nhiều commit. Ghi thành quy tắc cứng trong `AGENTS.md` mục 3.
  - Định nghĩa "app hoàn thiện" và tiêu chí chấp nhận G1–G6 nằm ở `doc/09-goal.md`.
- **Hệ quả**: mọi thay đổi sau này phải giữ đúng ba ràng buộc: tên Noffice, giấy phép MIT cho toàn bộ mã nguồn/tài liệu mới (thư viện bên thứ ba phải tương thích MIT), và lịch sử commit sạch một-commit-một-thay-đổi.

### ADR-010 — Cầu nối JNI viết tay thay UniFFI; mở tệp theo đường dẫn bản sao trong cacheDir; không commit Gradle wrapper (2026-12-26)
- **Bối cảnh**: GĐ 1 cần cầu nối Rust ↔ Kotlin ổn định, ít công cụ trên CI. UniFFI kéo theo runtime/JNA và bước sinh binding; truyền fd qua JNI (`dup`) phức tạp và một số `ContentProvider` không seek được; không nên commit `gradle-wrapper.jar` (tệp nhị phân) vào repo.
- **Quyết định**:
  - Dùng crate `jni` 0.21 + hàm `#[no_mangle] extern "system"` viết tay trong `office-ffi` (cdylib `liboffice_ffi.so`), khớp lớp Kotlin `core/NativeBridge` (`object` với `external fun`): `nativeApiVersion`, `nativeOpen`, `nativeClose`, `nativeRenderPage`, `nativeFlowHtml`, `nativeAsset`, `nativeViewport`. Giao thức: JSON cho dữ liệu có cấu trúc, HTML cho Flow, mảng byte (8 byte header width/height LE + RGBA) cho bitmap; mọi cửa vào bọc `catch_unwind`.
  - Kotlin sao chép URI vào `cacheDir/open/current` (tối đa 320 MB), truyền **đường dẫn** + tên hiển thị cho Rust; xóa bản sao khi đóng tài liệu hoặc mở tệp mới.
  - Không commit `gradlew`/`gradle-wrapper.jar`; CI cài Gradle 8.10.2 bằng `gradle/actions/setup-gradle@v4`, phát hiện project Android qua `android/settings.gradle.kts`, cài NDK 27.2.12479018 và dựng `.so` với `RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"` (trang 16 KB). Thêm bước kiểm tra `aapt2 dump permissions` để chặn APK có quyền `INTERNET`.
- **Hệ quả**: bớt một tầng sinh code, APK không kéo JNA; đổi lại tên hàm JNI phải khớp giữa Rust và Kotlin (dễ sai nếu đổi tên lớp/hàm) và `OfficeEngine.kt` tự chuyển JSON. UniFFI vẫn có thể quay lại nếu bề mặt FFI lớn nhanh. Mở tệp tốn thêm cache tạm bằng kích thước tệp (đã chặn ở 300 MiB) nhưng đơn giản, ổn định hơn. Cập nhật ADR-001, ADR-009 và doc/02, 05, 06, 07, 09.

### ADR-011 — PDF: trait `PdfEngine`/`PdfDocument` trong `office-common`, engine `hayro` mặc định, cache bitmap ở `Session` (2026-12-26)
- **Bối cảnh**: GĐ 2 cần render PDF bằng engine thuần Rust (`hayro` 0.10.0). Theo tài liệu docs.rs 0.10.0, `hayro_syntax::Pdf` là `Send + Sync` và `PdfData` có `From<Arc<T>>` (zero-copy). `FormatHandler::open` chỉ trả `DocumentIr`, không mang theo backend render.
- **Quyết định**:
  - Đặt hai trait `PdfEngine` + `PdfDocument` trong `office-common` (cùng `FormatHandler`, `Bitmap`, `Limits`) để `office-pdf` cài đặt mà không tạo phụ thuộc vòng; `office-core` chỉ làm việc với trait (E3). Thêm `FormatHandler::open_document` mặc định gọi `open`, trả `OpenedDocument { ir, pdf }`.
  - `HayroEngine::open` phân tích PDF một lần (`Pdf::new(Arc<Vec<u8>>)`), lấy kích thước trang; `HayroDocument` giữ luôn `Pdf` đã phân tích + kích thước trang, nên `Session` vẫn `Send + Sync` (theo trait) và không phân tích lại khi render. Mỗi lần render tạo `RenderCache` cục bộ; cache bitmap LRU của `Session` (96 MiB) tránh render lại khi cuộn/zoom.
  - `Session::render_page` kiểm tra `CancellationToken`, giới hạn trang, cache LRU theo `(trang, rộng, cao)` tính theo byte (`limits.cache_bytes`), rồi gọi `PdfDocument`. Lỗi cấu trúc → `Corrupted`, mọi lỗi giải mã (`LoadPdfError::Decryption`) → `Encrypted`, thiếu trang → `Corrupted`.
  - Bật bằng cờ Cargo `format-pdf` trong `office-core` (mặc định bật) và `pdf-hayro` trong `office-pdf` (mặc định bật); tắt `pdf-hayro` sẽ dùng engine dự phòng báo lỗi rõ để cắm engine khác (ví dụ pdfium sau này).
  - Thêm `PdfView` (Kotlin/Compose): `LazyColumn` tải trang lười, zoom hai ngón + nhấp đúp (bộ nhớ đệm 64 MiB phía Kotlin), chỉ báo trang, nhảy trang; mỗi trang lỗi hiện thông báo + nút thử lại, không làm hỏng các trang khác.
- **Hệ quả**: Đổi engine PDF chỉ cần cài `PdfEngine` mới và đổi cờ/`with_engine`, không sửa core/UI. Nếu sau này gặp PDF mà `Pdf` không an toàn khi chia sẻ đa luồng hoặc cần reset cache nội bộ, có thể chuyển sang luồng worker riêng mà không đổi trait. Giới hạn đã biết: Noffice không nhập mật khẩu nên PDF mã hóa báo `encrypted`; PDF dùng font chuẩn không nhúng chỉ hỗ trợ ký tự WinAnsi (chưa đủ `đ/ơ/ư` và dấu chồng — sẽ xử lý bằng font thay thế đóng gói khi hoàn thiện tiếng Việt PDF).

### ADR-012 — Ký APK bằng khóa ổn định từ secret và versionCode tăng theo run_number để cập nhật đè giữ dữ liệu (2026-12-28)
- **Bối cảnh**: trước đây `versionCode = 1` cố định và APK debug trên CI được ký bằng khóa debug tạm khác nhau mỗi runner, nên Android từ chối cài đè bản mới; người dùng phải gỡ app cũ (mất `filesDir`: bản sao tệp gần đây, index và tùy chọn) rồi mới cài lại.
- **Quyết định**: giữ nguyên `applicationId`; CI truyền `-PappVersionCode=${{ github.run_number }}` và `-PappVersionName=0.1.${{ github.run_number }}`. Khóa ký ổn định nằm trong secret của repo (`NOFFICE_KEYSTORE_BASE64` chứa keystore PKCS12, `NOFFICE_KEYSTORE_PASSWORD`, `NOFFICE_KEY_ALIAS`, `NOFFICE_KEY_PASSWORD`); job Android giải mã ra `$RUNNER_TEMP` và ghi `android/keystore.properties` (`storeType=PKCS12`) để Gradle ký cả bản debug lẫn release. Chưa cấu hình secret thì giữ khóa debug mặc định. `keystore.properties`, `*.keystore`, `*.jks` nằm trong `.gitignore`, không bao giờ commit.
- **Hệ quả**: cùng package + cùng khóa ký + `versionCode` tăng dần thì cài APK mới đè trực tiếp và giữ nguyên dữ liệu trong app. Lần chuyển sang khóa ổn định đầu tiên vẫn phải gỡ cài cũ một lần vì chữ ký khác khóa tạm trước đây (Android bắt buộc). Mất cả keystore lẫn secret thì phải gỡ cài lại từ bản ký bằng khóa mới.

### ADR-013 — Mở tệp qua fd trực tiếp (`/proc/self/fd`) thay vì chép toàn bộ vào cache (2026-12-29)
- **Bối cảnh**: đo trên máy thật thấy mở PDF/Word/XLSX chậm hơn các app office thông thường; chặng chép toàn bộ tệp từ provider qua `ContentResolver` vào cache rồi Rust đọc lại là chi phí không cần thiết khi fd seek được. ADR-010 từng chọn chép vào cache vì lo fd dup phức tạp và provider không seek được.
- **Quyết định**: khi `ParcelFileDescriptor` có `statSize >= 0`, truyền `/proc/self/fd/<fd>` cho lõi Rust (`DocSource` mở lại theo đường dẫn này, hint định dạng lấy từ tên hiển thị). Kích thước không xác định hoặc Rust báo lỗi `io` thì rơi xuống đường chép cache cũ; lỗi phân tích (hỏng, giới hạn, mã hóa) không thử lại. Tệp dưới 15MB vẫn được chép vào thư viện lịch sử sau khi mở thành công.
- **Hệ quả**: tệp lớn từ SAF/"Mở bằng" bỏ được một lượt chép-ghi toàn bộ trước khi đọc; provider không seek được vẫn mở bằng đường cũ. `/proc/self/fd` chỉ sống trong lúc `nativeOpen` đồng bộ rồi đóng ngay, vì mọi handler đã nạp dữ liệu cần thiết vào bộ nhớ/session khi mở xong.

### ADR-014 — Hạ tông nền kem chế độ sáng, tăng tương phản chữ và viền cả hai chế độ (2026-12-30)
- **Bối cảnh**: trên máy thật, người dùng thấy chế độ sáng hơi chói, chữ phụ và viền thẻ/ô mờ ở cả chế độ sáng lẫn tối. Nền cũ `#F4EDE0`/`#FBF6EC` quá sáng; viền `outlineVariant` chỉ 0.5dp và nhạt; `onSurfaceVariant` xám nhạt trên nền tối.
- **Quyết định**: nền sáng hạ xuống `#E6DAC4`, thẻ `#F1E8D7`; chữ chính `#1F1A13`, chữ phụ `#463C30`; viền `outlineVariant` `#88755D` (sáng) / `#5E6F89` (tối), nét viền 1dp thay 0.5dp. Chữ phụ chế độ tối nâng lên `#C2CCDA`, nền tối `#0B0E13`/`#171D26`. Mọi cặp chữ/nền đạt ≥ 4.5:1 (WCAG AA), viền đạt ≥ 3:1. Lưới bảng tính đậm hơn; nền cửa sổ lúc khởi động và CSS Flow (`flow_html.rs`, `FlowView.setBackgroundColor`) đồng bộ cùng palette.
- **Hệ quả**: giảm chói và dễ đọc hơn trên cả hai chế độ; màu CSS Flow và Compose phải đổi cùng nhau khi chỉnh palette sau này. Chưa kiểm chứng bằng mắt trên máy thật ở bản này.

## 8.2 Rủi ro và biện pháp

| # | Rủi ro | Khả năng | Ảnh hưởng | Biện pháp |
|---|---|---|---|---|
| R1 | Độ trung thực DOCX/PPTX thấp hơn kỳ vọng (font, bảng, layout, hiệu ứng) | Cao | Trung bình–cao | Đặt kỳ vọng "xem đơn giản hóa có cảnh báo"; làm theo vòng lặp fixture + golden; ưu tiên nội dung chính (chữ, bảng, ảnh, bố cục) trước hiệu ứng |
| R2 | `hayro` còn lỗi hoặc thay đổi API | Trung bình | Cao | Ghim phiên bản; bộ golden PDF sớm; trait `PdfEngine` cho phép chuyển pdfium |
| R3 | Bộ layout chữ (tiếng Việt, font thay thế, đo chữ) sai | Trung bình | Trung bình | Chọn một bộ thư viện chín (parley/cosmic-text), test tiếng Việt có dấu, đóng gói font metric-compatible |
| R4 | Bảng tính lớn gây tốn RAM/thời gian | Trung bình | Trung bình | Nạp theo trang tính, viewport query, `Limits`, cắt bớt có cảnh báo |
| R5 | Tệp độc hại (zip bomb, XML bomb, ảnh huge) | Trung bình | Cao | Lớp giải nén an toàn, Limits, fuzz, catch_unwind, không JS/OLE/macro |
| R6 | WebView rò rỉ dữ liệu hoặc bị lợi dụng | Thấp | Cao | Chỉ nạp HTML tự sinh, tắt JS, CSP, chặn điều hướng, review mỗi thay đổi FlowView |
| R7 | Build Android/NDK/JNI tốn thời gian, CI chậm | Trung bình | Trung bình | Nhát cắt dọc sớm ở GĐ 1, cache Gradle/Cargo trên CI, chỉ build ABI cần thiết cho PR (JNI thay UniFFI — ADR-010) |
| R8 | Phình APK do nhiều crate/font | Trung bình | Trung bình | Cờ Cargo theo định dạng, LTO/strip, ABI splits, chỉ đóng gói font thật cần |
| R9 | Yêu cầu trang bộ nhớ 16 KB của Android mới | Trung bình | Cao nếu bỏ qua | Kiểm tra sớm trên emulator/thiết bị phù hợp; tránh thư viện native không tương thích |
| R10 | Trượt phạm vi (thêm sửa, mạng, tài khoản, tính năng phụ) | Cao | Trung bình | Quy tắc trong `AGENTS.md`, mọi đề xuất vào mục 8.3 và quyết định có ý thức |
| R11 | Giấy phép thư viện/font không rõ | Thấp | Cao | Bảng `doc/05`, `cargo-deny` trên CI, kiểm tra thủ công font/asset trước khi thêm |
| R12 | Máy phát triển là điện thoại, không build được | Chắc chắn | Trung bình | Quy tắc không build trên máy; mọi thứ chạy CI; `office-cli` test logic thuần Rust trên CI |

## 8.3 Câu hỏi còn mở (cần người dùng quyết định trước GĐ 1)

> Đã chốt (ADR-009): tên app **Noffice**, package `com.khanhdocnope.noffice`, giấy phép **MIT**, kho mã GitHub `khanhdocnope/office`, build bằng GitHub Actions, mỗi thay đổi = 1 commit.

1. ~~Tên app, package, giấy phép dự án~~ — **đã chốt**: Noffice / `com.khanhdocnope.noffice` / MIT.
2. **UI thuần Rust hay Kotlin/Compose + Rust core?** Tài liệu đang chọn phương án lai (ADR-001). Nếu muốn UI thuần Rust (Slint/Dioxus/egui), cần đổi ADR-001 trước khi viết code.
3. **Android tối thiểu & ABI**: minSdk dự kiến và có cần `armeabi-v7a` (máy 32-bit) không? — *GĐ 1 tạm chốt*: minSdk 26, ABI `arm64-v8a` + `x86_64`; có thể bổ sung `armeabi-v7a` sau nếu cần.
4. **Máy thật để kiểm thử**: có thiết bị Android arm64 nào để kiểm tra thủ công ngoài emulator CI không?
5. **Ưu tiên định dạng**: giữ thứ tự PDF → XLSX → DOCX → PPTX, hay đổi (ví dụ DOCX trước XLSX)? — *GĐ 1 tạm giữ* thứ tự PDF → XLSX/CSV → DOCX → PPTX.
6. **Có cần hỗ trợ tiếng Việt cho tệp TXT/CSV mã hóa cũ (Windows-1258/CP1258, UTF-16)** ngay từ GĐ 1 không? — *GĐ 1 đã hỗ trợ* UTF-8 (có/không BOM) và UTF-16 LE/BE có BOM; CP1258 chưa hỗ trợ (cần thêm `encoding_rs`).
7. **PDF mã hóa mật khẩu**: có cần mở PDF có mật khẩu (người dùng tự nhập) không, hay chỉ báo "chưa hỗ trợ"? (Liên quan việc có đóng gói pdfium hay không.)
8. **Định dạng nhị phân cũ (DOC/XLS/PPT)** có phải yêu cầu bắt buộc cho bản phát hành đầu không?
9. **"Mở gần đây"**: có cho phép lưu URI + vị trí đọc trên máy không, hay app phải hoàn toàn không lưu gì?
10. ~~Ai viết code và chạy CI~~ — **đã chốt**: GitHub Actions của repo `khanhdocnope/office`. Còn lại: có cần build/ký bản release (không chỉ APK debug) và có điện thoại thật để kiểm thử thủ công không?
