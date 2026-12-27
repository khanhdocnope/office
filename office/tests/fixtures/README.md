# Bộ dữ liệu mẫu (fixtures) của Noffice

Mọi tệp mẫu trong thư mục này **do dự án Noffice tự sinh** bằng script đi kèm, không chứa dữ liệu cá nhân hay tài liệu thật, và phát hành theo giấy phép MIT của dự án (xem [`LICENSE`](../../LICENSE)).

## PDF — `tests/fixtures/pdf/`

- Sinh lại bằng: `python3 tests/fixtures/pdf/make_fixtures.py` (chỉ dùng thư viện chuẩn Python, không cần mạng).
- Gồm 30 tệp:
  - **24 PDF hợp lệ** để render: văn bản ASCII, tiếng Việt WinAnsi (`vn_winansi.pdf`), bảng kẻ khung, bảng có nền màu, ảnh RGB nhúng (`image.pdf`), nhiều trang (3 trang khổ khác nhau, 12 trang), trang lớn 2000×3000 pt, trang xoay 90°, hình khối/đường cong/clip, trong suốt 50%, nhiều font và cỡ chữ, màu chữ, văn bản dài 45 dòng, hai cột, số/ký hiệu, trang nhỏ 72×72 pt, trang trắng, poster, nền màu toàn trang.
  - **6 tệp lỗi**: `corrupted.pdf` (không phải PDF), `truncated.pdf` (cắt cụt), `empty.pdf` (rỗng), `bad_magic.pdf` (có magic `%PDF-` nhưng cấu trúc rác), `header_only.pdf`, `encrypted.pdf` (mã hóa RC4 40-bit, mật khẩu người dùng `noffice` — phải báo lỗi `encrypted`).
- Giới hạn đã biết của fixture tiếng Việt: PDF mẫu dùng font chuẩn Helvetica mã hóa WinAnsi (không nhúng font), nên chỉ chứa được các chữ cái Latin-1 (à á â ã è é ê ì í ò ó ô õ ù ú ý). Các ký tự như `đ`, `ơ`, `ư`, dấu chồng hai tầng (ế, ộ, ữ) cần font TTF nhúng; bộ fixture cho trường hợp đó sẽ bổ sung khi làm PDF có font nhúng/tiếng Việt đầy đủ, hoặc khi hoàn thiện G6.

## Ảnh golden PDF — `tests/golden/pdf/`

- Danh sách trường hợp: `tests/golden/pdf/cases.json`.
- Kiểm tra/so sánh trên CI: `python3 tests/golden/check_golden.py --cli target/debug/office-cli` (xem `.github/workflows/ci.yml`, job `golden`).
- Ảnh golden do `office-cli` sinh trên CI rồi được chốt vào repo; khi thay đổi renderer có chủ đích, chạy lại với `NOFFICE_UPDATE_GOLDEN=1` và review ảnh thay đổi trong cùng commit.
