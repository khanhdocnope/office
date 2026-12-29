# Noffice

[![CI](https://github.com/khanhdocnope/office/actions/workflows/ci.yml/badge.svg)](https://github.com/khanhdocnope/office/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Ứng dụng Android **chỉ xem** tệp Word (`.docx`), PDF và bảng tính (`.xlsx`, `.csv`); PowerPoint (`.pptx`) chưa hỗ trợ. Lõi xử lý viết bằng **Rust**, giao diện mỏng bằng Kotlin/Jetpack Compose. Hoàn toàn ngoại tuyến, không xin quyền ghi, không thu thập dữ liệu.

> **Trạng thái (2026-12-29):** app Compose mở được **TXT/Markdown**, **PDF** (`office-pdf` + hayro, `PdfView` cuộn/zoom/nhảy trang, 27 ảnh golden trên CI), **XLSX/CSV** (lưới ảo hóa, chép giá trị ô, golden bảng tính trên CI) và **DOCX** (đọc sang Flow rồi HTML/WebView; kèm DOC/RTF/ODT, XLS/XLSB/ODS ở bộ đọc bảng tính). PPTX chưa làm. Đã chạy bước đầu trên máy thật của người dùng; mở tài liệu còn chậm nên đã thêm phản hồi tiến độ theo giai đoạn khi chép/đọc tệp. CI build APK và đăng lên Artifacts. Goal hoàn thiện: [`doc/09-goal.md`](doc/09-goal.md).

## Tài liệu

- Mục lục thiết kế: [`doc/README.md`](doc/README.md)
- Đích cần đạt tới: [`doc/09-goal.md`](doc/09-goal.md)
- Quy tắc làm việc (agent & người đóng góp): [`AGENTS.md`](AGENTS.md)

## Build

Chỉ build trên **GitHub Actions** (`.github/workflows/ci.yml`) hoặc máy phát triển được phép; **không** build trên điện thoại đang dùng (xem `AGENTS.md`).

- Job `rust`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Job `android`: cài JDK 17, Android SDK 35, NDK 27.2.12479018, Gradle 8.10.2 (không commit wrapper jar), dựng `.so` cho `arm64-v8a` + `x86_64` bằng `cargo-ndk`, rồi build `assembleRelease` khi repo đã cấu hình khóa ký ổn định (ngược lại `assembleDebug`); kiểm tra APK không có quyền `INTERNET`; đăng APK ở mục **Artifacts** (`noffice-apk`).

Lệnh build thủ công trên máy phát triển (không chạy trên điện thoại):

```sh
cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build --release -p office-ffi
gradle -p android assembleDebug
```

Công cụ desktop để kiểm tra nhanh: `cargo run -p office-cli -- info|html|render|viewport <tệp> …`.

### Cập nhật APK trên điện thoại

Mỗi lần CI chạy, `versionCode` tự tăng theo số thứ tự run và APK được ký bằng khóa ổn định lưu trong secret của repo (xem ADR-012), nên tải APK mới rồi bấm cài đặt sẽ cập nhật đè lên bản cũ và giữ nguyên dữ liệu trong app như file đã mở gần đây. Riêng lần chuyển sang khóa ký ổn định đầu tiên, Android bắt buộc gỡ bản cài bằng khóa tạm trước đó một lần.

## Cấu trúc nhanh

- `crates/office-ir`: Document IR (`Flow`, `Paged`, `Sheet`, `PdfRef`) có `schema_version`.
- `crates/office-common`: `OfficeError`, `Limits`, `DocSource`, zip/XML an toàn, trait `FormatHandler`.
- `crates/office-txt`: đọc TXT và Markdown → Flow.
- `crates/office-render`: Flow → HTML/CSS an toàn (các renderer khác thêm ở GĐ 3–5).
- `crates/office-core`: `Engine`, registry định dạng, session, DTO JSON, tính viewport bảng tính.
- `crates/office-ffi`: cầu nối JNI (`liboffice_ffi.so`); `crates/office-cli`: công cụ desktop.
- `android/`: app Kotlin + Jetpack Compose (không quyền `INTERNET`, WebView chỉ đọc cho Flow).

Giới hạn đã biết: TXT chỉ UTF-8/UTF-16 có BOM (chưa CP1258); PDF mã hóa báo lỗi (không nhập mật khẩu); PDF dùng font chuẩn không nhúng chỉ hỗ trợ WinAnsi (thiếu `đ/ơ/ư` và dấu chồng); DOCX đã có bộ đọc nhưng chưa nghiệm thu đủ bộ mẫu trên máy thật; PPTX chưa hỗ trợ; tệp từ 15MB không lưu vào lịch sử gần đây; kiểm thử máy thật mới ở bước đầu và chưa có số đo hiệu năng chính thức.

## Giấy phép

[MIT](LICENSE) © 2026 khanhdocnope
