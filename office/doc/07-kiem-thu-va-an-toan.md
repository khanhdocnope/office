# 07 — Kiểm thử, an toàn dữ liệu và hiệu năng

> Tất cả việc chạy test, sinh ảnh golden, fuzz, benchmark đều thực hiện **trên CI hoặc máy được phép**, không bao giờ trên điện thoại đang dùng (xem `AGENTS.md`). Tài liệu này mô tả những gì sẽ làm khi có mã nguồn.

## 7.1 Tệp là dữ liệu không đáng tin

Mọi tệp mở đều được đối xử như dữ liệu độc hại. Các tầng bảo vệ, theo thứ tự:

1. **Probe** chỉ đọc tối đa vài KB đầu (ví dụ 8 KB) — không tin đuôi tệp/MIME, nhưng dùng đuôi làm gợi ý khi magic không rõ.
2. **Lớp nguồn (`DocSource`)** đếm số byte đã đọc, kiểm tra kích thước tối đa trước khi làm gì.
3. **Lớp giải nén an toàn** (bọc `zip`): tổng byte giải nén tối đa, số mục tối đa, tỉ lệ nén tối đa cho từng mục, từ chối đường dẫn tuyệt đối/`..`, không bao giờ giải nén ra đường dẫn do tệp chỉ định (chỉ đọc vào bộ nhớ hoặc tên nội bộ do mình sinh).
4. **Lớp XML**: `roxmltree` (DOM chỉ đọc) với `allow_dtd = false`, tự soi byte đầu để từ chối `DOCTYPE`/`ENTITY`, giới hạn `nodes_limit`; kích thước một mục XML tối đa 64 MiB. (Có thể thêm `quick-xml` streaming cho tài liệu XML rất lớn ở giai đoạn sau.)
5. **Lớp phân tích**: mọi vòng lặp phụ thuộc dữ liệu phải có kiểm tra `CancellationToken` định kỳ và giới hạn số lượng (trang, slide, ô, shape, đoạn, ảnh).
6. **Lớp giải mã ảnh**: kiểm tra kích thước ảnh trước khi giải mã; giới hạn pixel tối đa (ví dụ 50 MPixel — chốt khi đo); không hỗ trợ định dạng ảnh lạ.
7. **Biên FFI**: `catch_unwind` quanh mọi lời gọi, biến panic thành `OfficeError::Internal`; không rò rỉ handle (đóng trong `close` và khi `Drop`).
8. **Lớp WebView**: JS tắt, không file/content access, CSP chặt, chặn điều hướng, chỉ render HTML do Rust sinh.
9. **Không thực thi**: không macro, không công thức, không script, không liên kết tự động mở, không nhúng đối tượng OLE.

### Giới hạn mặc định dự kiến (`Limits`)

| Hạng mục | Giá trị khởi điểm | Ghi chú |
|---|---|---|
| Kích thước tệp tối đa | 300 MB | Cấu hình được; PDF/bảng tính lớn hơn có thể nâng khi đo |
| Tổng byte giải nén tối đa (OOXML) | 1 GB | Và theo từng loại: text ≤ 256 MB, media ≤ 512 MB |
| Số mục zip tối đa | 10.000 | |
| Tỉ lệ nén tối đa một mục | 200:1 | Chống zip bomb |
| Độ sâu XML tối đa | 256 | |
| Kích thước một nút text XML tối đa | 32 MB | |
| Số trang PDF / slide tối đa | 10.000 / 2.000 | |
| Số ô đọc tối đa mỗi trang tính | 5.000.000 ô không rỗng | Phần còn lại báo cảnh báo bị cắt |
| Số shape mỗi slide tối đa | 5.000 | |
| Ảnh: pixel tối đa | 50 MPixel | |
| Thời gian mở tối đa | 30 s hoặc hủy bởi người dùng | |
| Thời gian render một trang tối đa | 15 s (trả ảnh lỗi cho trang đó) | |
| Cạnh bitmap tối đa | 4096 px mỗi chiều | Vượt → render theo ô |
| Cache bitmap | 64–128 MB | LRU theo byte, chốt khi đo |

Các con số trên là **điểm khởi đầu**, sẽ chỉnh sau khi đo thực tế trên CI/thiết bị; mọi thay đổi phải cập nhật bảng này.

Từ GĐ 1, `office_common::Limits::default()` đã cài các giới hạn dùng được ngay: tệp 300 MiB, tổng giải nén 1 GiB, 10.000 mục zip, mục đơn 256 MiB, tỉ lệ nén 200:1, XML 64 MiB, `nodes_limit` 3.000.000, văn bản 64 MiB, tổng asset 512 MiB, ảnh 50 MPixel, 10.000 trang, 2.000 slide, 200 sheet, 5.000.000 ô/sheet, 5.000 shape/slide, cạnh bitmap 4096 px, cache 96 MiB. Các giới hạn thời gian và cắt bớt theo từng parser sẽ áp dụng khi làm định dạng tương ứng.

## 7.2 Các tầng kiểm thử

| Tầng | Chạy ở đâu | Nội dung |
|---|---|---|
| Unit test Rust | CI (Linux host) | Parse từng phần nhỏ (XML→IR), tính viewport, định dạng số/ngày, escape HTML, lớp Limits, xử lý lỗi |
| Test tích hợp crate | CI | Mở từng fixture → kiểm tra `DocumentIr` (hoặc JSON snapshot), số trang/sheet/slide, warnings |
| Golden ảnh | CI | `office-cli render` ra PNG; so sánh với ảnh chuẩn (ngưỡng khác biệt pixel + tỉ lệ %), lưu diff khi lệch |
| Test FFI | CI + thiết bị | Unit test Rust cho JSON/DTO và `catch_unwind`; CI kiểm tra biên dịch `.so` (arm64-v8a, x86_64) và APK; gọi JNI thật trên emulator/thiết bị (GĐ 2+ và GĐ 6) |
| Unit test Kotlin | CI (JVM) | Ánh xạ lỗi → thông báo, chuyển JSON → DTO, sao chép URI → cache (sẽ thêm; GĐ 1 chưa có) |
| UI test Android | CI (emulator, nếu hạ tầng cho phép; tối thiểu thủ công) | Mở tệp mẫu, cuộn, đóng, xoay màn hình |
| Fuzz | CI theo lịch (nightly) | `cargo-fuzz` cho probe, zip-reader, parser XML→IR, lớp giới hạn; mục tiêu không panic/OOM |
| Benchmark | CI theo lịch | Thời gian mở/render, bộ nhớ đỉnh; so với ngưỡng đã chốt |

## 7.3 Bộ dữ liệu mẫu (fixtures)

- Mỗi định dạng có thư mục `tests/fixtures/<fmt>/` với ít nhất: 1 tệp tối giản, 1 tệp thực tế nhiều trang/sheet, 1 tệp tiếng Việt có dấu, 1 tệp chứa đối tượng lạ (gây `Fallback`/warning), và các tệp xấu: rỗng, cắt cụt, magic sai, zip bomb thu nhỏ, XML lồng sâu, XML có thực thể, đường dẫn `../`.
- Mọi tệp mẫu phải có **nguồn và giấy phép rõ ràng** (tự tạo bằng công cụ hoặc mẫu mở), ghi trong `tests/fixtures/README.md`. Không đưa tài liệu cá nhân/thật của người dùng vào repo.
- Tệp lớn dùng để benchmark được **sinh bằng script** trong CI, không commit.
- Ảnh golden nằm ở `tests/golden/<fmt>/`; khi thay đổi renderer có chủ đích thì cập nhật ảnh trong cùng PR kèm mô tả lý do.

## 7.4 Quy trình sửa lỗi hiển thị

1. Tái hiện bằng `office-cli` trên desktop/CI (không cần dựng APK): `office-cli html|render|info`.
2. Thêm fixture tối giản vào bộ test (ẩn danh, không chứa dữ liệu người dùng).
3. Sửa parser/renderer; thêm test khẳng định điều đúng.
4. Nếu là giới hạn chấp nhận được: ghi vào mục "Giới hạn đã biết" của tài liệu định dạng và thêm `Warning` tương ứng.

## 7.5 Ngân sách hiệu năng (mục tiêu ban đầu — phải đo lại)

| Chỉ số | Mục tiêu | Cách đo |
|---|---|---|
| Trang PDF đầu tiên hiển thị | ≤ 1,0 s (tệp ≤ 20 MB, máy tầm trung) | Log mốc thời gian trong app + thiết bị thật |
| Chuyển trang PDF (cache) | ≤ 50 ms | Macrobenchmark/khung hình |
| Mở slide PPTX đầu tiên | ≤ 1,5 s | Như trên |
| Cuộn bảng tính 100k dòng | ≥ 55 fps khi vuốt | Macrobenchmark |
| Mở DOCX 50 trang | ≤ 1,5 s tới nội dung | Log + WebView load |
| Bộ nhớ đỉnh khi xem PDF 200 trang | ≤ 250 MB | `dumpsys meminfo`/profiler |
| Thời gian đóng tài liệu | ≤ 100 ms (trừ hủy tác vụ đang chạy) | Log |

## 7.6 Quyền riêng tư và quyền hệ thống

- Manifest **không** có `INTERNET`; không thư viện mạng.
- Không xin quyền đọc/ghi bộ nhớ; chỉ dùng URI do người dùng cấp qua SAF/Intent. Nếu cần lưu "mở gần đây", xin quyền truy cập lâu dài cho đúng URI đó (`takePersistableUriPermission`) và cho phép xóa lịch sử.
- Bản sao tệp đang mở và mọi tệp tạm chỉ nằm trong `cacheDir` nội bộ (`cacheDir/open/current`), được xóa khi đóng tài liệu hoặc khi mở tệp mới, và bị hệ thống thu hồi khi cần; không ghi ra bộ nhớ ngoài.
- Không log nội dung tài liệu; log gỡ lỗi chỉ có mã lỗi/cảnh báo và tên định dạng, tắt trong bản phát hành.
- Chính sách riêng tư ngắn gọn: "Ứng dụng không thu thập, không truyền, không lưu trữ dữ liệu của bạn ra ngoài thiết bị."

## 7.7 Kiểm tra trước phát hành

- [ ] Không có quyền `INTERNET` trong APK cuối.
- [ ] APK chạy trên Android cũ nhất được hỗ trợ và Android mới nhất; thử cả trang bộ nhớ 16 KB nếu có.
- [ ] Mở thử bộ fixture đầy đủ trên thiết bị thật (arm64), gồm tệp xấu.
- [ ] Không crash khi xoay màn hình, ngắt ứng dụng (process death) rồi mở lại, đóng tài liệu khi đang render, vuốt nhanh.
- [ ] APK có ký release; không chứa mã debug/log nội dung; kích thước từng ABI được ghi lại.
- [ ] Giấy phép của mọi thư viện/font đã được kiểm tra (`cargo-deny` + rà soát thủ công) và có màn hình "Giấy phép mã nguồn mở".
- [ ] Tài liệu giới hạn đã biết khớp với hành vi thực tế.
