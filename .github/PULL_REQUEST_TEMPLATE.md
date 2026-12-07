## Tóm tắt thay đổi
Mô tả ngắn gọn mục đích của Pull Request và các tệp chính thay đổi.

## Liên kết Issue
Closes #

## Checklist tự kiểm tra trước khi review
- [ ] Đã chạy `python scripts/verify_ios12_web.py --self-test` (0 vi phạm ES5/CSS cho iOS 12.5.8 WebKit)
- [ ] Đã chạy `cargo test --all-targets` (tất cả unit test đạt)
- [ ] Đã chạy `cargo clippy --all-targets -- -D warnings` (0 cảnh báo)
- [ ] Đã chạy `cargo build --release` và kiểm tra thực tế (hoặc `--self-test`)
- [ ] Không commit tệp nhạy cảm (`config.json`) hay binary biên dịch (`*.exe`, `*.ipa`, `*.apk`, `*.log`)
- [ ] Không phá vỡ luồng encoder H.264 chống mờ và chế độ 0% idle tray sleep
