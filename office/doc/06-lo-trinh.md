# 06 — Lộ trình triển khai

> Ước lượng là **độ lớn tương đối** cho một người làm bán thời gian, chưa tính thời gian học công cụ. Mọi ước lượng phải được xem lại sau giai đoạn 1. Mã nguồn chỉ được viết khi người dùng giao việc; **mọi build/test chạy trên CI hoặc máy được phép, không bao giờ trên điện thoại**.

## 6.1 Nguyên tắc lộ trình

1. **Nhát cắt dọc mỏng trước**: một định dạng dễ (TXT) đi xuyên suốt SAF → FFI → IR → UI → CI, để chứng minh kiến trúc và quy trình build trước khi đụng định dạng khó.
2. **Giá trị trước, độ khó sau**: PDF ngay sau đó vì rủi ro thấp, giá trị cao và là mẫu cho mọi view dạng bitmap.
3. **Mỗi giai đoạn có tiêu chí hoàn thành đo được** trên CI; không chuyển giai đoạn khi tiêu chí chưa đạt.
4. **Không làm tính năng ngoài phạm vi** dù "dễ": mọi đề xuất thêm ghi vào "Câu hỏi còn mở" để quyết định sau.

## 6.2 Tổng quan các giai đoạn

| GĐ | Tên | Kết quả chính | Ước lượng |
|---|---|---|---|
| 0 | Tài liệu & quy tắc | `doc/`, `AGENTS.md` (đang ở đây) | xong |
| 1 | Khung xương + nhát cắt TXT | Workspace crate, IR, FFI JNI, app Compose mở tệp TXT qua SAF, CI xanh | 1–2 tuần |
| 2 | PDF | PdfEngine + hayro, PdfView cuộn/zoom/nhảy trang, cache bitmap, golden ảnh | 1–2 tuần |
| 3 | Bảng tính XLSX/CSV | Sheet IR, đọc calamine + XML thô, SheetView ảo hóa, copy ô | 2–4 tuần |
| 4 | Word DOCX | Flow IR, đọc OOXML, Flow→HTML, FlowView WebView khóa cứng | 2–4 tuần |
| 5 | PowerPoint PPTX | Paged IR, bố cục slide, renderer raster (hình + chữ), SlideView | 4–8 tuần |
| 6 | Gia cố & định dạng mở rộng | Bảo mật/giới hạn, fuzz, hiệu năng, ODF/CSV nâng cao, tùy chọn PDF mã hóa, ghi chú phát hành | 2–4 tuần |
| 7 | (Tùy chọn) tính năng mới | Tìm kiếm, outline/thumbnail, chia sẻ, in, xuất PDF, … qua các "cửa sau" | theo yêu cầu |

## 6.3 Chi tiết từng giai đoạn

### Giai đoạn 0 — Tài liệu & quy tắc ✅

- Đầu ra: bộ tài liệu trong `doc/`, `AGENTS.md`, `LICENSE` (MIT), `README.md`, `.github/workflows/ci.yml` (kiểm tra tài liệu; job Rust/Android tự bật khi có mã nguồn), `doc/09-goal.md` (định nghĩa app hoàn thiện).
- Tiêu chí: mục lục đầy đủ, quyết định chính có ADR, quy tắc "không build trên máy" và "mỗi thay đổi = 1 commit" rõ ràng, tên app **Noffice**, kho mã đã kết nối `origin`.
- Còn mở: trả lời các câu hỏi trong `doc/08` mục 8.3 (minSdk/ABI, UI thuần Rust hay không, thứ tự ưu tiên định dạng, máy kiểm thử thật).

### Giai đoạn 1 — Khung xương + TXT đầu-cuối

Việc:

- Tạo workspace Cargo: `office-ir`, `office-common`, `office-core`, `office-txt`, `office-render` (chỉ HTML Flow), `office-ffi`, `office-cli`; project `android/` với Compose tối thiểu.
- IR v1 đủ 4 loại (Flow tối giản dùng ngay; Paged/Sheet/PdfRef có kiểu nhưng chưa có handler), `DocSource` (đường dẫn tệp + giới hạn kích thước), `Limits`, `OfficeError`, `FormatRegistry` + `FormatHandler` (trait mở rộng E1/E3), handler TXT + Markdown.
- Cầu nối JNI viết tay (ADR-010): `office-ffi` cdylib `liboffice_ffi.so` + Kotlin `core/NativeBridge`/`core/OfficeEngine`; các hàm `nativeApiVersion`, `nativeOpen`, `nativeClose`, `nativeRenderPage`, `nativeFlowHtml`, `nativeAsset`, `nativeViewport`.
- Android: nhận `ACTION_VIEW`/`ACTION_SEND`/`OpenDocument`, sao chép URI vào `cacheDir/open/current` rồi truyền đường dẫn; màn hình `HomeScreen`, `DocumentScreen`, `FlowView` (WebView khóa cứng), `ErrorScreen`; không quyền `INTERNET`.
- CI (`ubuntu-latest`, GitHub Actions — `.github/workflows/ci.yml`): `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`; dựng `.so` bằng `cargo-ndk` (arm64-v8a + x86_64, NDK 27.2.12479018, cờ căn trang 16 KB); cài Gradle 8.10.2 trên CI (không commit wrapper jar), `gradle assembleDebug`; kiểm tra APK bằng `aapt2` không có quyền `INTERNET`; upload APK debug làm artifact. **Chưa có unit test Kotlin riêng**, chưa chạy instrumentation trên thiết bị thật.

Tiêu chí hoàn thành:

- Tệp TXT UTF-8 mở được từ trình quản lý tệp trên emulator (kiểm tra thủ công 1 lần) và hiển thị đúng tiếng Việt có dấu.
- Tệp nhị phân bất kỳ báo "Chưa hỗ trợ định dạng này", không sập.
- CI xanh, APK debug tải được từ artifact.

### Giai đoạn 2 — PDF

Việc:

- `office-pdf`: trait `PdfEngine`, cài đặt `hayro` (cờ `pdf-hayro`), ghim phiên bản, đóng gói font thay thế cần thiết.
- `Session` cache bitmap LRU theo byte; hủy tác vụ; render theo yêu cầu (trang + scale); lỗi từng trang trả ảnh lỗi.
- `office-cli render` → PNG để soi lỗi và sinh golden trên CI (một bộ PDF mẫu nhỏ, giấy phép rõ ràng).
- Android: `PdfView` cuộn dọc, zoom (double-tap/pinch), chỉ báo trang, nhảy trang; tải trang lười; xử lý PDF có mật khẩu → thông báo chưa hỗ trợ.

Tiêu chí hoàn thành:

- 20–30 PDF mẫu (văn bản, tiếng Việt, bảng, ảnh, nhiều trang, trang lớn) render không crash; ảnh golden khớp ở CI (hoặc khác biệt có giải trình).
- Tệp PDF hỏng/cắt cụt báo lỗi rõ ràng; hủy render khi vuốt nhanh không rò bộ nhớ.
- Đo sơ bộ: trang đầu hiển thị trong ~1 giây trên emulator/máy thật (ghi số thật vào báo cáo, không đoán).

### Giai đoạn 3 — Bảng tính XLSX/CSV

Việc:

- `office-xlsx` → `SheetDoc`: giá trị + chuỗi hiển thị qua `calamine`; bổ sung `roxmltree` (DOM có giới hạn nút) cho style, merge, độ rộng cột/chiều cao dòng, ẩn/hiện, freeze, ngày 1904, tên sheet; xử lý công thức = giá trị cache (không có cache → đánh dấu).
- Viewport bảng tính: `office_core::sheet_view::viewport` hiện đã có DTO + tính kích thước/gộp ô; GĐ 3 hoàn thiện style/định dạng số và tối ưu theo nhu cầu UI.
- `office-csv` (hoặc trong `office-xlsx`): CSV → `SheetDoc` một trang.
- Android: `SheetView` ảo hóa (cuộn mượt tới hàng nghìn dòng), thanh chọn sheet, vẽ style cơ bản (đậm/nghiêng/màu/nền/viền/căn lề/xuống dòng), gộp ô, đóng băng, copy giá trị ô.
- Test: fixtures nhỏ + 1 tệp lớn sinh bằng script (không lưu trong git) để đo hiệu năng trên CI.

Tiêu chí hoàn thành:

- Mở đúng 15–20 tệp mẫu (nhiều sheet, ô gộp, ngày/tiền tệ/số thập phân theo locale, sheet ẩn, cột rộng, ô tràn).
- Cuộn 100.000 dòng không giật trên máy thật (đo bằng Macrobenchmark hoặc mắt thường có ghi nhận).
- File hỏng/zip bomb bị chặn bởi `Limits` với lỗi rõ ràng.

### Giai đoạn 4 — Word DOCX (+ TXT/MD hoàn thiện)

Việc:

- `office-docx` → `FlowDoc`: đoạn, run style, heading, list (numbering), bảng (gộp ô), ảnh, ngắt trang, header/footer ở mức đơn giản, hyperlink (chỉ chữ), fallback cho OMML/SmartArt/chart.
- `office-render::flow_html`: HTML5 + CSS nội tuyến, ảnh qua asset id, dark mode cơ bản.
- Android: nạp HTML qua `shouldInterceptRequest` (không file access, không JS), thanh tiến trình/cảnh báo, chọn/copy chữ hoạt động.
- Kiểm thử bằng fixture DOCX tự tạo (hoặc tải từ bộ mẫu có giấy phép, ghi nguồn) + so sánh ảnh chụp WebView/HTML trên CI nếu khả thi, tối thiểu so sánh cấu trúc HTML.

Tiêu chí hoàn thành:

- 20+ tệp DOCX mẫu (văn bản dài, bảng lồng, danh sách nhiều cấp, ảnh lớn, tài liệu tiếng Việt) hiển thị đầy đủ nội dung chính, không mất đoạn, không crash.
- Tài liệu có đối tượng lạ hiện khung thay thế + cảnh báo, phần còn lại vẫn đọc được.
- Không rò rỉ / không treo WebView khi đóng tài liệu.

### Giai đoạn 5 — PowerPoint PPTX

Việc (chia nhỏ để kiểm soát rủi ro):

- 5a. `office-pptx` → `PagedDoc`: giải nén, thứ tự slide, kích thước, theme màu/font, placeholder kế thừa slide→layout→master, shape cơ bản (rect/ellipse/line/ảnh/text), bảng, nhóm.
- 5b. Renderer raster: `tiny-skia` + bộ layout chữ (chọn `parley` hoặc `cosmic-text` sau khi thử trên CI); font đóng gói + font hệ thống; vẽ chữ, xuống dòng, bullet; xoay/lật; clip; ảnh crop.
- 5c. Android `SlideView`: vuốt ngang/chuyển slide, chỉ số slide, zoom, danh sách cảnh báo; ghi chú ở khay dưới (đơn giản).
- Test fixture PPTX nhiều mẫu; so sánh ảnh golden trên CI (tự chụp từ chính renderer ở lần đầu, review bằng mắt các lần đổi).

Tiêu chí hoàn thành:

- 15–20 slide mẫu (layout title/content, ảnh nền, bảng, nhóm, tiếng Việt có dấu, xoay) hiển thị đúng bố cục và nội dung chính.
- Chart/SmartArt/media hiện khung + alt text + cảnh báo.
- Render một slide 1080p trong thời gian chấp nhận được (ghi số đo thật).

### Giai đoạn 6 — Gia cố và mở rộng định dạng

- Tăng cường `Limits`, fuzz cho probe/zip/xml/parser (chạy theo lịch trên CI), `cargo-deny`, kiểm tra rò bộ nhớ khi mở/đóng lặp lại, kiểm tra APK trên Android 15+ với trang 16 KB nếu có thiết bị/emulator.
- Đo hiệu năng thật, tối ưu APK (ABI splits, R8), kiểm tra accessibility, dark mode, xoay màn hình, cấu hình lại (process death → mở lại tài liệu).
- Tùy chọn: bộ đọc ODT/ODS/ODP, PDF mã hóa qua pdfium, DOC/XLS/PPT nhị phân cũ (chỉ khi có nhu cầu rõ).
- Tài liệu người dùng: định dạng hỗ trợ, giới hạn đã biết, chính sách riêng tư (không thu thập gì).

## 6.4 Thứ tự ưu tiên khi thời gian hạn chế

1. Giai đoạn 1 + 2 (TXT + PDF) → đã là một app PDF viewer dùng được.
2. Giai đoạn 3 (bảng tính) → nhu cầu cao, rủi ro trung bình.
3. Giai đoạn 4 (DOCX) → nhu cầu cao, rủi ro trung bình-cao.
4. Giai đoạn 5 (PPTX) → nhu cầu thấp hơn, rủi ro cao nhất; làm sau cùng.
5. Giai đoạn 6 → trước khi phát hành thật.

## 6.5 Các mốc kiểm tra (gate)

- **Gate A (sau GĐ 1)**: FFI + CI + SAF chạy thông. Nếu không đạt, không làm tiếp định dạng nào.
- **Gate B (sau GĐ 2)**: ảnh golden PDF ổn định trên CI; quyết định có giữ hayro làm mặc định hay bật pdfium (ghi ADR).
- **Gate C (sau GĐ 4)**: đánh giá lại trải nghiệm DOCX; quyết định làm PPTX tự viết hay tạm dừng để làm tính năng khác.
- **Gate D (sau GĐ 6)**: đủ điều kiện phát hành beta.
