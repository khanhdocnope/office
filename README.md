# Noffice

[![CI](https://github.com/khanhdocnope/office/actions/workflows/ci.yml/badge.svg)](https://github.com/khanhdocnope/office/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Ứng dụng Android **chỉ xem** tệp Word (`.docx`), PDF, bảng tính (`.xlsx`, `.csv`) và PowerPoint (`.pptx`). Lõi xử lý viết bằng **Rust**, giao diện mỏng bằng Kotlin/Jetpack Compose. Hoàn toàn ngoại tuyến, không xin quyền ghi, không thu thập dữ liệu.

> **Trạng thái (2026-12-26):** repo mới có tài liệu thiết kế, chưa có mã nguồn và chưa có APK. Goal hoàn thiện: xem [`doc/09-goal.md`](doc/09-goal.md).

## Tài liệu

- Mục lục thiết kế: [`doc/README.md`](doc/README.md)
- Đích cần đạt tới: [`doc/09-goal.md`](doc/09-goal.md)
- Quy tắc làm việc (agent & người đóng góp): [`AGENTS.md`](AGENTS.md)

## Build

Chỉ build trên **GitHub Actions** (`.github/workflows/ci.yml`); không build trên điện thoại. Khi mã nguồn được thêm vào, workflow sẽ tự chạy kiểm tra Rust và build APK debug rồi đăng lên mục Artifacts của lần chạy.

## Giấy phép

[MIT](LICENSE) © 2026 khanhdocnope
