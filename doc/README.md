# Noffice — Tài liệu thiết kế

> Trạng thái: **đã có mã nguồn** PDF, XLSX/CSV, DOCX (kèm DOC/RTF/ODT), TXT/Markdown (2026-12-29); PPTX chưa làm. Đã chạy bước đầu trên máy thật; DOCX/XLSX chưa nghiệm thu đủ mẫu. Mọi thay đổi thiết kế ghi vào đây trước khi viết code.
> Tên app: **Noffice** · Package dự kiến: `com.khanhdocnope.noffice` · Giấy phép: **MIT** · Kho mã: <https://github.com/khanhdocnope/office> · Build trên GitHub Actions (`.github/workflows/ci.yml`).

Noffice là app Android **chỉ xem** tệp Word, PDF, bảng tính, PowerPoint. Lõi xử lý viết hoàn toàn bằng **Rust** (đọc, dựng mô hình tài liệu, render); giao diện là lớp Kotlin/Jetpack Compose mỏng. Mục tiêu: mở tệp nhanh, hiển thị trung thực ở mức chấp nhận được, không mạng, không quyền ghi, và có sẵn các điểm mở rộng rõ ràng để sau này nâng cấp mà không phải viết lại. Đích hoàn thiện của app: [`09-goal.md`](09-goal.md).

## Đọc theo thứ tự

| # | File | Nội dung |
|---|---|---|
| 1 | [01-pham-vi-va-muc-tieu.md](01-pham-vi-va-muc-tieu.md) | Vấn đề, người dùng, phạm vi định dạng/tính năng, yêu cầu phi chức năng |
| 2 | [02-kien-truc-tong-the.md](02-kien-truc-tong-the.md) | Kiến trúc, phân lớp, crate, luồng dữ liệu, xử lý lỗi |
| 3 | [03-mo-hinh-du-lieu-va-render.md](03-mo-hinh-du-lieu-va-render.md) | Document IR và chiến lược render cho từng định dạng |
| 4 | [04-cua-mo-rong.md](04-cua-mo-rong.md) | Các "cửa sau" để nâng cấp: trait, capability, IR, cờ tính năng |
| 5 | [05-thu-vien-va-giay-phep.md](05-thu-vien-va-giay-phep.md) | Thư viện Rust/Android dự kiến, lý do chọn/loại, giấy phép |
| 6 | [06-lo-trinh.md](06-lo-trinh.md) | Lộ trình theo giai đoạn, tiêu chí hoàn thành, ước lượng |
| 7 | [07-kiem-thu-va-an-toan.md](07-kiem-thu-va-an-toan.md) | Kiểm thử (chạy trên CI), dữ liệu mẫu, giới hạn an toàn, hiệu năng |
| 8 | [08-rui-ro-va-quyet-dinh.md](08-rui-ro-va-quyet-dinh.md) | Nhật ký quyết định (ADR), rủi ro, câu hỏi còn mở |
| 9 | [09-goal.md](09-goal.md) | Goal "app hoàn thiện": định nghĩa, tiêu chí chấp nhận, cách theo dõi |

Quy tắc làm việc cho agent/người đóng góp: [`../AGENTS.md`](../AGENTS.md). Giấy phép: [`../LICENSE`](../LICENSE) (MIT).

## Tóm tắt trong 10 dòng

- **Kiến trúc**: Kotlin/Compose mỏng (SAF, vòng đời, zoom, WebView, lưới bảng tính) ↔ JNI viết tay (ADR-010) ↔ Rust `office-core` (registry định dạng, session, giới hạn, IR, renderer).
- **Bốn loại tài liệu**: `Flow` (DOCX, TXT, MD → HTML trong WebView), `Paged` (PPTX → bitmap từng slide), `Sheet` (XLSX/CSV → lưới ảo hóa), `Pdf` (trang PDF → bitmap). Tất cả đi qua một IR có phiên bản.
- **PDF**: mặc định `hayro` (Rust thuần, MIT/Apache-2.0); `pdfium-render` là engine dự phòng sau cùng một trait.
- **Bảng tính**: `calamine` đọc giá trị/định dạng; phần bổ sung bằng XML thô khi cần style/merge. Công thức chỉ hiển thị giá trị đã tính sẵn trong tệp.
- **Word/PowerPoint**: tự viết bộ đọc OOXML bằng `zip` + `quick-xml`; không nhúng LibreOffice hay engine C++ nặng.
- **"Cửa sau"**: registry handler + capability flag; IR serialize được, có `schema_version`; trait `PdfEngine`/`FlowRenderer`; session + command layer dự phòng; cờ Cargo theo định dạng; crate `office-cli` để render ngoài Android.
- **Không bao giờ** trong MVP: chỉnh sửa, tạo mới, ghi đè tệp gốc, mạng, tài khoản, analytics, macro, JavaScript.
- **Build/test chỉ trên GitHub Actions** (`ci.yml`: Android NDK + cargo-ndk + Gradle); điện thoại chỉ đọc/sửa tài liệu.
- **Quy trình**: mỗi thay đổi/nâng cấp là đúng **1 commit** (Conventional Commits), đẩy lên `origin main`; tài liệu, quy tắc, CI nằm trong [`../AGENTS.md`](../AGENTS.md).
- **Thứ tự làm**: PDF trước (rủi ro thấp, giá trị cao), rồi XLSX, DOCX, PPTX; định dạng nhị phân cũ (DOC/XLS/PPT) để giai đoạn sau.
- **Điểm khó nhất** là độ trung thực của DOCX/PPTX (font, bảng, layout) — chấp nhận "xem đơn giản hóa" có cảnh báo thay vì cố đạt 100%.
