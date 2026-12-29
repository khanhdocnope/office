# 09 — Goal: hoàn thiện Noffice

> Đây là định nghĩa "app hoàn thiện" cho dự án. Một thay đổi chỉ được coi là đóng góp vào goal nếu đưa ít nhất một mục trong mục 9.3 từ "chưa" sang "đạt". Cập nhật bảng trạng thái mỗi khi có thay đổi đạt mốc (trong cùng commit của thay đổi đó).

## 9.1 Tuyên bố goal

**Hoàn thiện Noffice**: một ứng dụng Android mã nguồn mở (MIT), cài được từ APK do GitHub Actions build, **chỉ xem** được các tệp PDF, Word (`.docx`), bảng tính (`.xlsx`, `.csv`) và PowerPoint (`.pptx`) thường gặp, hoàn toàn ngoại tuyến, không xin quyền ghi, không thu thập dữ liệu, hoạt động ổn định trên thiết bị Android thật (arm64) và có kiến trúc mở để nâng cấp tiếp (tìm kiếm, chú thích, chỉnh sửa, xuất PDF, …) mà không phải viết lại.

## 9.2 Điều kiện để tuyên bố "hoàn thiện" (Definition of Done của app)

App được coi là hoàn thiện khi **tất cả** các điều kiện sau đúng:

1. **Mã nguồn công khai** tại <https://github.com/khanhdocnope/office>, giấy phép MIT, có README hướng dẫn cài đặt/kiến trúc/giới hạn đã biết.
2. **CI xanh** trên `main`: kiểm tra định dạng/clippy/test Rust, dựng `.so`, build APK (debug; release ký bằng secret nếu có), chạy golden ảnh.
3. **APK cài được** trên thiết bị Android thật (arm64) và trên emulator; mở tệp qua "Mở bằng" và qua trình chọn tệp đều được.
4. **Bốn định dạng lõi đạt tiêu chí chấp nhận** (mục 9.3): PDF, XLSX/CSV, DOCX, PPTX — không crash với toàn bộ bộ fixture, kể cả tệp xấu.
5. **Yêu cầu phi chức năng đạt**: không có quyền `INTERNET` trong APK cuối; không ghi ra bộ nhớ ngoài; thời gian mở trang/slide đầu và bộ nhớ đỉnh đạt ngưỡng đã chốt trong `doc/07` (có số đo thật ghi lại).
6. **Quy trình chất lượng đạt**: fuzz chạy theo lịch không tìm thấy panic mới trong thời gian quan sát; mọi lỗi đã biết ghi trong tài liệu; golden ảnh ổn định.
7. **Tài liệu khớp thực tế**: `doc/` được cập nhật theo sản phẩm cuối; danh sách giới hạn đã biết; màn hình giấy phép mã nguồn mở trong app; chính sách riêng tư.
8. **Bàn giao**: phát hành ít nhất một bản `v1.0.0` (tag + GitHub Release kèm APK và mã checksum, ghi chú phát hành).
9. **Cửa sau còn nguyên**: các điểm mở rộng E1–E6 trong `doc/04` hiện diện trong code (registry, capability, IR có `schema_version`, trait engine/renderer, command layer, cờ Cargo, facade FFI) và có ít nhất một test chứng minh thay thế được (ví dụ test với engine giả hoặc renderer giả).

## 9.3 Tiêu chí chấp nhận theo định dạng

| # | Hạng mục | Tiêu chí đạt | Trạng thái |
|---|---|---|---|
| G1 | Khung xương + TXT | Mở TXT tiếng Việt qua SAF, hiển thị đúng, FFI JNI chạy (ADR-010), CI xanh, APK debug trong artifact | Một phần — CI xanh (run 51981073956, artifact `noffice-debug-apk` 9.6 MB); đã chạy bước đầu trên máy thật của người dùng (2026-12-29) nhưng chưa có biên bản nghiệm thu và số đo hiệu năng |
| G2 | PDF | 20–30 PDF mẫu (văn bản, tiếng Việt, bảng, ảnh, nhiều trang, trang lớn) hiển thị đúng; cuộn/zoom/nhảy trang; PDF hỏng/mật khẩu báo rõ; golden ảnh ổn định trên CI | Một phần — CI xanh (run 51985465567, commit `13a609f`): Rust test (gồm PDF hỏng/mã hóa → `Corrupted`/`Encrypted`), 30 fixture PDF (24 hợp lệ + 6 lỗi), 27 ảnh golden PDF chốt và ổn định giữa các lần CI, APK debug 14,45 MB không `INTERNET`. Còn thiếu: biên bản nghiệm thu trên máy thật cho cuộn/zoom/nhảy trang (đã chạy bước đầu, mở tài liệu còn chậm; đã thêm tiến độ theo giai đoạn ở commit `ccdfbbe`) và font tiếng Việt đầy đủ (hiện WinAnsi cho chữ không nhúng) |
| G3 | Bảng tính XLSX/CSV | 15–20 mẫu (nhiều sheet, gộp ô, định dạng số/ngày/tiền, cột rộng, ô tràn, sheet ẩn, freeze) hiển thị đúng; cuộn 100.000 dòng mượt; copy giá trị ô; zip bomb bị chặn | Một phần — đã có `office-xlsx` (XLSX/CSV, kèm XLS/XLSB/ODS), `SheetView` ảo hóa theo cửa sổ dòng/cột, 17 fixture xlsx + 11 csv và golden bảng tính xanh trên CI; chưa nghiệm thu cuộn 100.000 dòng, chép ô và chặn zip bomb trên máy thật |
| G4 | Word DOCX (+ MD) | 20+ mẫu (văn bản dài, tiêu đề, danh sách nhiều cấp, bảng gộp ô, ảnh, tiếng Việt) hiển thị đủ nội dung chính; chọn/copy chữ; đối tượng lạ → khung thay thế + cảnh báo | Một phần — đã có `office-docx` đọc DOCX/DOC/RTF/ODT sang Flow rồi HTML/WebView, đối tượng lạ hiện khung thay thế kèm cảnh báo; chưa có bộ fixture DOCX trong `tests/` và chưa nghiệm thu 20+ mẫu trên máy thật |
| G5 | PowerPoint PPTX | 15–20 mẫu (layout title/content, ảnh nền, bảng, nhóm, xoay, tiếng Việt có dấu) đúng bố cục và nội dung chính; chart/SmartArt → thay thế + cảnh báo; chuyển slide, zoom | Chưa — mới có kiểu IR `Paged` và màn hình placeholder; manifest đã khai MIME PPTX nhưng chưa xem được slide |
| G6 | Gia cố & phát hành | Bảo mật/giới hạn, fuzz, hiệu năng đạt ngưỡng, accessibility cơ bản, dark mode, xoay màn hình, process death; APK release + tag `v1.0.0` | Chưa — hạ tầng ký ổn định và `versionCode` tự tăng để cập nhật đè giữ dữ liệu đã có (ADR-012, `60d42ac`); fuzz, đo hiệu năng, accessibility và release `v1.0.0` chưa làm |

Quy tắc đánh dấu: chỉ đổi "Chưa" → "Đạt" khi tiêu chí được chứng minh bởi CI xanh hoặc biên bản kiểm tra thủ công ghi trong PR/commit; nêu rõ bằng chứng ở phần báo cáo.

## 9.4 Không nằm trong goal (không dùng để trì hoãn)

- Chỉnh sửa/tạo tệp Office, đánh giá công thức, macro, OCR, chuyển đổi định dạng, in, xuất PDF, tìm kiếm, chú thích — **không** thuộc goal v1.0 (chỉ giữ cửa sau).
- Định dạng nhị phân cũ DOC/XLS/PPT, ODT/ODS/ODP, PDF mã hóa: ngoài goal v1.0, làm sau nếu có nhu cầu (trừ khi người dùng đổi quyết định).
- iOS, desktop, bản web: ngoài goal.
- Quảng cáo, tài khoản, đồng bộ đám mây: không bao giờ.

## 9.5 Cách theo dõi

- Mỗi giai đoạn trong `doc/06` tương ứng một nhóm tiêu chí G1–G6; khi hoàn thành giai đoạn nào, cập nhật bảng 9.3 trong cùng commit.
- Mốc kiểm tra (gate) A–D ở `doc/06` mục 6.5 là điều kiện chuyển tiếp, không thay thế tiêu chí ở đây.
- Khi goal đạt, thêm ADR ghi nhận phát hành `v1.0.0` và đóng mục "Câu hỏi còn mở" liên quan.

## 9.6 Trạng thái hiện tại

- Giai đoạn 0 (tài liệu, quy tắc, license, CI kiểm tra tài liệu): **đạt**.
- Giai đoạn 1: mã nguồn Rust + Android + CI đã được viết và **CI xanh** trên `main` (commit `b2ea703`, run <https://github.com/khanhdocnope/office/actions/runs/51981073956>: job docs, Rust fmt/clippy/test, Android APK debug đều thành công; artifact `noffice-debug-apk`, 9.6 MB, `aapt2 dump permissions` không có `INTERNET`). Phần chưa kiểm chứng: biên bản nghiệm thu và số đo trên thiết bị (người dùng xác nhận bước đầu đã chạy được trên máy thật, 2026-12-29).
- Giai đoạn 2 (PDF): **CI xanh** trên `main` (commit `13a609f`, run <https://github.com/khanhdocnope/office/actions/runs/51985465567>: docs, Rust fmt/clippy/test, Android APK debug, Golden ảnh PDF đều thành công; artifact `noffice-debug-apk` 14,45 MB, không có `INTERNET`). 27 ảnh golden trong `tests/golden/pdf/` do CI sinh và cho kết quả giống hệt giữa hai lần chạy trước khi chốt; `office-cli` đã render đúng 24 mẫu PDF (văn bản, WinAnsi tiếng Việt, bảng, ảnh nhúng, 12 trang, trang 2000×3000 pt, xoay 90°, trong suốt). Phần chưa kiểm chứng: biên bản nghiệm thu thao tác cuộn/zoom/nhảy trang trên máy thật (đã chạy bước đầu từ phản hồi người dùng, 2026-12-29). Phần tiếng Việt PDF chưa nhúng font mới dùng WinAnsi; `đ/ơ/ư` và dấu chồng cần bổ sung font thay thế (ghi nhận ở phần còn mở).
- Giai đoạn 3 (XLSX/CSV) và 4 (DOCX): mã nguồn đã có và CI xanh tới commit `60d42ac` (run dispatch 52225134280 ký APK bằng khóa ổn định); G3/G4 ở mức **một phần** theo bảng 9.3 vì chưa nghiệm thu đủ mẫu trên máy thật và G4 chưa có fixture DOCX.
- Cập nhật trên máy thật (2026-12-29): các bước đầu đã chạy được trên máy của người dùng; mở PDF/Word/XLSX còn chậm và thiếu phản hồi tức thì nên đã thêm tiến độ theo giai đoạn khi chép/đọc tệp (`ccdfbbe`). Chưa có số đo hiệu năng chính thức.
- Các tiêu chí G5–G6: **chưa đạt** (PPTX chưa làm; gia cố và phát hành chưa xong).
