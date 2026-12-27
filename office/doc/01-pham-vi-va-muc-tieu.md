# 01 — Phạm vi và mục tiêu

## 1.0 Thông tin dự án

| Mục | Giá trị |
|---|---|
| Tên app | **Noffice** |
| Package dự kiến | `com.khanhdocnope.noffice` |
| Giấy phép | **MIT** (`LICENSE` ở gốc repo) |
| Kho mã | <https://github.com/khanhdocnope/office> (nhánh `main`) |
| Nền tảng | Android, lõi Rust + Kotlin/Compose |
| Build | GitHub Actions (`.github/workflows/ci.yml`) |
| Đích hoàn thiện | [`09-goal.md`](09-goal.md) |

## 1.1 Vấn đề

Trên điện thoại, người dùng thường xuyên nhận được tệp Office/PDF qua chat, email, trình duyệt và chỉ cần **xem nhanh**. Các app hiện có thường nặng, nhiều tính năng không dùng, có quảng cáo hoặc yêu cầu đăng nhập/tải lên máy chủ. Noffice giải quyết đúng một việc: mở tệp và hiển thị nó, hoàn toàn ngoại tuyến, không xin quyền ghi.

## 1.2 Người dùng và tình huống chính

- Người dùng phổ thông mở tệp từ ứng dụng khác qua "Mở bằng" (Android `ACTION_VIEW`), hoặc chọn trong trình quản lý tệp (`ACTION_OPEN_DOCUMENT`).
- Tình huống điển hình: đọc hợp đồng PDF, xem báo giá XLSX, xem slide PPTX, đọc văn bản DOCX — tất cả ở chế độ xem, có thể phóng to/thu nhỏ.
- Không có tài khoản, không có màn hình đăng nhập, không có mạng.

## 1.3 Phạm vi tính năng

### Trong phạm vi (MVP)

| Nhóm | Tính năng |
|---|---|
| Mở tệp | Nhận `ACTION_VIEW`/`ACTION_OPEN_DOCUMENT`/chia sẻ từ app khác; đọc qua file descriptor (SAF), không cần quyền bộ nhớ |
| Điều hướng | Danh sách tệp mở gần đây (chỉ lưu URI + vị trí đọc, tùy chọn, có thể tắt), đóng tài liệu |
| PDF | Cuộn dọc từng trang, nhảy tới trang, chỉ số trang, zoom |
| Word (DOCX) | Xem dòng chảy văn bản: tiêu đề, đoạn, định dạng chữ cơ bản, danh sách, bảng, ảnh, ngắt trang; chọn/copy văn bản (miễn phí nhờ WebView) |
| Bảng tính (XLSX, CSV) | Xem theo trang tính, lưới ảo hóa, giá trị đã định dạng, gộp ô, độ rộng cột/chiều cao dòng, cuộn ngang/dọc, copy giá trị ô |
| PowerPoint (PPTX) | Xem từng slide dưới dạng ảnh bitmap, vuốt ngang/chọn slide, zoom, ghi chú người nói (nếu có, dạng văn bản) |
| Văn bản | TXT, Markdown (hiển thị đơn giản), CSV như bảng tính |
| Chung | Giao diện sáng/tối theo hệ thống, xoay màn hình, mở lại đúng vị trí trang gần nhất (tùy chọn), thông báo lỗi rõ ràng khi tệp hỏng/mã hóa/không hỗ trợ |

### Để giai đoạn sau (chỉ để điểm mở rộng, chưa làm)

- Tìm kiếm trong tài liệu, trích xuất văn bản, mục lục/outline, thumbnail trang/slide.
- Định dạng văn phòng khác: ODT/ODS/ODP, RTF, XLSM/XLSB, và **định dạng nhị phân cũ** DOC/XLS/PPT.
- PDF có mật khẩu, PDF ký số (chỉ hiển thị thông tin).
- Chú thích, tô sáng, điền form, in, xuất PDF, chỉnh sửa, "Lưu bản sao".
- Chia sẻ/trích xuất trang.

### Ngoài phạm vi (không làm)

- Tạo mới/chỉnh sửa/lưu đè tệp Office, đánh giá công thức, chạy macro/VBA/JavaScript.
- Đồng bộ đám mây, tài khoản, quảng cáo, analytics, thu thập dữ liệu, tải lên máy chủ.
- OCR, chuyển đổi định dạng, nén/giải nén do người dùng yêu cầu.

## 1.4 Hỗ trợ định dạng theo giai đoạn

| Định dạng | Đuôi | Ưu tiên | Cách xử lý | Ghi chú |
|---|---|---|---|---|
| PDF | `.pdf` | MVP | Engine PDF (Rust) → bitmap | Mục tiêu chính |
| Word (OOXML) | `.docx`, `.dotx` | MVP | OOXML → Flow IR → HTML | Không hỗ trợ đầy đủ mọi đối tượng nhúng |
| Excel (OOXML) | `.xlsx`, `.xlsm` | MVP | OOXML → Sheet IR → lưới | Chỉ hiển thị giá trị đã có sẵn |
| PowerPoint (OOXML) | `.pptx`, `.ppsx` | MVP | OOXML → Paged IR → bitmap | Đối tượng phức tạp hiển thị thay thế |
| Văn bản | `.txt`, `.md` | MVP | Flow IR → HTML | Miễn phí khi đã có pipeline Flow |
| Bảng tính văn bản | `.csv` | MVP | Sheet IR → lưới | Đoán phân cách `,`/`;`/tab |
| OpenDocument | `.odt`, `.ods`, `.odp` | Sau | Bộ đọc riêng nếu đủ nhu cầu | Cùng kiến trúc handler |
| Word/Excel/PowerPoint nhị phân cũ | `.doc`, `.xls`, `.ppt` | Sau | Bộ đọc CFB/OLE2 riêng hoặc crate được chọn | Khó, ưu tiên thấp |
| Khác | `.rtf`, `.xlsb`, … | Không hứa | Trả lỗi "chưa hỗ trợ" | Không hiển thị nút giả |

Quy tắc: định dạng chưa có handler thì UI báo "Chưa hỗ trợ định dạng này" — **không** cố mở bằng trình xem khác, không mở webview ra ngoài.

## 1.5 Yêu cầu phi chức năng

| Mã | Yêu cầu | Mức mục tiêu (chốt lại khi đo thật trên CI/thiết bị) |
|---|---|---|
| NF-1 | Ngoại tuyến hoàn toàn | App không có quyền `INTERNET`; không có mã mạng |
| NF-2 | Riêng tư | Tệp không rời thiết bị; không analytics; cache chỉ trong bộ nhớ đệm riêng của app, xóa được |
| NF-3 | Quyền tối thiểu | Chỉ đọc qua URI được cấp; không xin quyền bộ nhớ/storage |
| NF-4 | Thời gian mở | Tệp điển hình: trang/trang chiếu đầu hiển thị trong vòng ~1 giây trên máy tầm trung (mục tiêu, chưa đo) |
| NF-5 | Kích thước tệp | Mở được tệp tới hàng trăm MB với bộ nhớ tỉ lệ theo phần đang xem (PDF/bảng tính tải lười); có giới hạn cứng cấu hình được |
| NF-6 | Kích thước app | Ưu tiên nhỏ gọn; cắt ABI, LTO, strip; tránh engine C++ nặng trừ khi bật cờ |
| NF-7 | Tương thích | Android tối thiểu và SDK mục tiêu: **chốt khi triển khai**; bắt buộc hỗ trợ trang bộ nhớ 16 KB (yêu cầu của Android 15+ cho thư viện native) |
| NF-8 | Ổn định | Tệp hỏng/độc hại không làm sập app; mọi panic được chặn ở biên FFI |
| NF-9 | ABI | `arm64-v8a` bắt buộc; `armeabi-v7a` tùy chọn; `x86_64` cho emulator/CI |
| NF-10 | Truy cập | Hỗ trợ TalkBack ở mức cơ bản (nhãn nút, chỉ số trang); vùng chạm ≥ 48dp |

## 1.6 Nguyên tắc thiết kế

1. **Một việc, làm tốt**: xem tài liệu. Không có màn hình thừa, không có tab khám phá.
2. **Rust giữ toàn bộ logic**: nhận dạng định dạng, phân tích cú pháp, mô hình tài liệu, bố cục, render, giới hạn an toàn. Kotlin chỉ là vỏ hệ điều hành và vẽ những gì Rust đưa ra.
3. **Trung thực nhưng không cố chấp**: gặp cấu trúc chưa hỗ trợ thì hiển thị thay thế hợp lý (khung + alt text) và ghi cảnh báo, không bỏ cả tài liệu, không hiển thị sai lệch âm thầm.
4. **Mọi thứ có thể thay thế**: bộ đọc định dạng, engine PDF, cách render đều nằm sau trait; IR có phiên bản.
5. **An toàn từ đầu**: tệp là dữ liệu không đáng tin; mọi giới hạn (kích thước, thời gian, đệ quy) là một phần của hợp đồng core, không phải việc làm sau.
6. **Chỉ xem, nhưng không tự khóa mình**: không có đường ghi vào tệp gốc, nhưng mô hình trong bộ nhớ được thiết kế để sau này có thể sửa và ghi ra bản sao.
