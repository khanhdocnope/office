# Quy tắc làm việc trong repo này (AGENTS.md)

Đọc file này trước khi làm bất cứ việc gì trong repo. Áp dụng cho mọi AI agent và mọi người đóng góp.

## 1. Bối cảnh

- Repo là dự án **Noffice**: app Android **chỉ xem** tệp Word, PDF, bảng tính, PowerPoint. Lõi viết bằng **Rust**, giao diện mỏng bằng Kotlin/Compose.
- Tên hiển thị: **Noffice**. Package dự kiến: `com.khanhdocnope.noffice`. Giấy phép dự án: **MIT** (xem [`LICENSE`](LICENSE)).
- Kho mã: `origin` = <https://github.com/khanhdocnope/office> (nhánh chính `main`).
- Trạng thái: repo **chỉ chứa tài liệu thiết kế** trong `doc/` và cấu hình CI; chưa có mã nguồn, chưa có build.
- Mục lục tài liệu: [`doc/README.md`](doc/README.md). Đích cần đạt tới: [`doc/09-goal.md`](doc/09-goal.md).

## 2. Quy tắc cứng — máy chạy là điện thoại, KHÔNG build

1. **KHÔNG chạy** `cargo` (mọi lệnh: `build`, `run`, `test`, `check`, `clippy`, `fetch`, `install`, …), `rustup`, `rustc`, `gradle`, `gradlew`, `adb`, `ndk-build`, `cmake` hay trình quản lý gói nặng (`pkg install`, `apt`, `npm install`, …).
2. **KHÔNG tải** crate, Rust toolchain, Android SDK/NDK, Gradle distribution, dependency hay dữ liệu test lớn.
3. **KHÔNG chạy test nặng**, benchmark, sinh ảnh golden, fuzz hay bất cứ tác vụ tốn CPU/RAM/ổ đĩa kéo dài trên máy.
4. Chỉ được **đọc, ghi, sửa, tạo file văn bản** (Markdown, YAML CI, cấu hình nhỏ, giấy phép).
5. Build và kiểm thử **chỉ diễn ra trên GitHub Actions** (workflow trong `.github/workflows/`) hoặc trên máy khác, khi người dùng cho phép. Nếu người dùng yêu cầu viết mã nguồn ở máy này: chỉ viết code, **không build**, và phải nói rõ "chưa được biên dịch / chưa được kiểm thử".
6. Không xóa, không ghi đè công việc có sẵn của người dùng khi chưa hỏi. Không `push --force`, không viết lại lịch sử đã đẩy lên `origin` (trừ khi người dùng yêu cầu rõ).

## 3. Git — mỗi thay đổi, nâng cấp là MỘT commit

1. **Mỗi thay đổi hoặc nâng cấp hoàn chỉnh = đúng 1 commit**, tự chứa (kèm cập nhật tài liệu/test liên quan trong cùng commit). Không tách một thay đổi logic ra nhiều commit; không gộp nhiều thay đổi không liên quan vào một commit.
2. Commit message theo **Conventional Commits**, tiếng Việt hoặc tiếng Anh đều được, ví dụ: `docs: lập kế hoạch ban đầu cho Noffice`, `feat(pdf): thêm PdfView cuộn và zoom`, `fix(xlsx): sửa ô gộp tràn viewport`, `ci: thêm workflow build APK`. Tiêu đề ngắn gọn (< 72 ký tự), thân (nếu cần) giải thích **vì sao**, không liệt kê lại file.
3. Trước khi commit: xem `git status` và `git diff --staged`, chỉ staging đúng file thuộc thay đổi. Không commit file rác, bí mật, token, file build, tệp tài liệu cá nhân.
4. Sau khi commit: đẩy lên `origin main` (`git push origin main`) nếu người dùng không nói khác; báo lại hash commit. Không dùng `--amend` cho commit đã đẩy.
5. Việc chưa xong, đang thử nghiệm thì không commit lên `main`; dùng nhánh `feat/…`, `fix/…` và mở PR (CI sẽ chạy).
6. Thay đổi chỉ ở tài liệu/quy tắc/CI cũng là một commit như mọi thay đổi khác — không có ngoại lệ "commit sau".

## 4. CI/CD — GitHub Actions là nơi build

- Mọi build/test nằm trong `.github/workflows/`. Workflow hiện có: `ci.yml` (kiểm tra tài liệu; job Rust và Android tự bật khi có `Cargo.toml` / `android/gradlew`).
- Khi thêm mã nguồn Rust: bổ sung job chạy `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`; dựng `.so` Android bằng `cargo-ndk`; build APK debug bằng Gradle; upload artifact.
- Không đưa khóa bí mật vào workflow; chỉ dùng `GITHUB_TOKEN` mặc định khi cần. Ký release chỉ làm bằng secret của repo khi người dùng cấu hình.
- Workflow phải xanh trước khi coi một thay đổi mã nguồn là xong; nếu không có mã nguồn, job tương ứng được phép bỏ qua (skip) chứ không được đỏ giả.

## 5. Quy tắc phạm vi sản phẩm

- Sản phẩm là **trình xem read-only**. Không thêm và không thiết kế tính năng chỉnh sửa, tạo mới, ghi đè tệp gốc, đồng bộ đám mây, tài khoản, quảng cáo, analytics, mạng.
- Tính năng tương lai (tìm kiếm, chú thích, chỉnh sửa, xuất PDF, in, …) chỉ được để dưới dạng **điểm mở rộng**: trait, capability flag, cờ Cargo, phiên bản IR. Không viết sẵn code cho chúng khi chưa được giao.
- Mọi tính năng "để cửa sau" phải nằm trong [`doc/04-cua-mo-rong.md`](doc/04-cua-mo-rong.md); không tự ý thêm cơ chế mới ngoài danh sách đó mà không cập nhật tài liệu.
- Giấy phép sản phẩm là **MIT**. Thư viện bên thứ ba phải tương thích MIT: chỉ dùng MIT/Apache-2.0/BSD/MPL-2.0/OFL; **cấm** AGPL/GPL/SSPL trong sản phẩm (ví dụ MuPDF, Poppler, LibreOffice) trừ khi người dùng đổi giấy phép dự án.

## 6. Quy tắc viết tài liệu

- Ngôn ngữ: **tiếng Việt**, thuật ngữ kỹ thuật giữ nguyên tiếng Anh (IR, handler, renderer, viewport, …).
- Mỗi file một chủ đề, có tiêu đề cấp 1, các mục đánh số; dùng liên kết tương đối giữa các file trong `doc/`.
- Khi thay đổi thiết kế: sửa **đúng file chủ đề** và thêm/cập nhật một ADR trong [`doc/08-rui-ro-va-quyet-dinh.md`](doc/08-rui-ro-va-quyet-dinh.md). `doc/README.md` là mục lục, phải cập nhật khi thêm/bớt file.
- **Không bịa** số liệu, phiên bản crate, license, benchmark. Cái gì chưa xác minh thì ghi rõ "chưa kiểm chứng" hoặc "chốt khi triển khai".
- Thư viện mới phải được ghi vào [`doc/05-thu-vien-va-giay-phep.md`](doc/05-thu-vien-va-giay-phep.md) kèm license.
- Không hứa hẹn độ trung thực tuyệt đối: mọi giới hạn đã biết phải ghi vào tài liệu tương ứng.

## 7. Định nghĩa "xong" cho một thay đổi

- Nội dung đúng phạm vi, nhất quán với các file khác (số liệu, tên crate, tên khái niệm phải khớp).
- Có cập nhật mục lục/ADR nếu cần; nếu là mã nguồn thì CI xanh (hoặc ghi rõ chưa chạy được CI vì lý do gì).
- Không tạo file rác, không đụng tới `doc/` ngoài chủ đề.
- Đúng **một commit** cho thay đổi (mục 3), đã đẩy lên `origin main` nếu được phép.
- Báo cáo ngắn gọn những gì đã đổi, hash commit, và những điểm còn mở.

## 8. Việc đang mở

- Xem mục "Câu hỏi còn mở" trong [`doc/08-rui-ro-va-quyet-dinh.md`](doc/08-rui-ro-va-quyet-dinh.md), lộ trình trong [`doc/06-lo-trinh.md`](doc/06-lo-trinh.md) và đích hoàn thiện trong [`doc/09-goal.md`](doc/09-goal.md).
