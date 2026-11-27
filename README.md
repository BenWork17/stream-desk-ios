# StreamDesk iOS (Rust Native v2.1)

Ứng dụng Windows viết hoàn toàn bằng **Rust**, đóng gói thành **1 file `StreamDeskIOS.exe` duy nhất (~6 MB)** (không cần Python, không hiện cửa sổ CMD đen, thu gọn chạy ngầm trong khay hệ thống Windows), biến **iPad (kể cả iPad Air 1 chạy iOS 12.5.8)** hoặc điện thoại thành **Màn hình phụ mở rộng 4:4:4 siêu nét + Max FPS** kiêm **Stream Deck cảm ứng chuẩn Elgato**.

## Cài đặt & Chạy nhanh
1. Nếu vừa clone repo mới từ GitHub, chạy 1 lần script tải bộ công cụ phụ trợ (`cloudflared.exe` & `VDD Control`):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\download-deps.ps1
   ```
2. Nhấp đúp **`StreamDeskIOS.exe`** tại thư mục gốc để chạy.

## Tính năng nổi bật (v2.1)
* **Thu gọn chạy ngầm dưới khay hệ thống (System Tray):** Bấm nút **`✕`** hoặc **`Ẩn chạy ngầm`** để ẩn gọn hoàn toàn khỏi màn hình và thanh Taskbar — **iPad vẫn giữ kết nối liên tục không bị ngắt**. Click vào biểu tượng StreamDesk góc phải Taskbar để mở lại giao diện, hoặc chuột phải ➔ **Thoát hẳn** để dừng server.
* **Chế độ `Siêu nét Max 4:4:4` (Retina 2K • 120Hz Engine):**
  * Dùng chuẩn lấy mẫu màu **`4:4:4` (`SamplingFactor::F_1_1`)** không nén màu, giữ chữ nhỏ & dấu tiếng Việt sắc nét tuyệt đối như cắm cáp HDMI.
  * Mã hóa trực tiếp từ bộ nhớ **BGRA** của Windows (`timeBeginPeriod(1)` mở khóa timer 1ms, lưới 48 mảnh tự ghép dải ngang, đường ống 6 khung WebSocket zero-copy, tự làm nét `Q=96 4:4:4` sau `100 ms`).
  * Hỗ trợ độ phân giải gốc Retina **`2048 x 1536`** của iPad Air 1 (chọn `2048 x 1536` + Scale `150%` trong Windows Display Settings cho Màn 3 để nét tuyệt đối từng điểm ảnh!).
* **Ghim ra Màn hình chính iPad 1 lần dùng vĩnh viễn:**
  * Lưu cố định mã PIN 6 số & cấu hình trong `config.json`.
  * Hỗ trợ 4 chế độ mạng: **LAN cố định (`.local`)**, **ngrok Tĩnh (Miễn phí)**, **Cloudflare Domain cố định (Token)** và **Cloudflare nhanh**.
  * Tích hợp sẵn **Apple Touch Icon PNG 180×180** (`/icon.png`).
* **Stream Deck 16 phím chuẩn Elgato / SF Symbols:** Toàn bộ icon SVG nét mảnh 2px đồng bộ, phím nổi dark-glass kèm đồng hồ số trực tiếp.

## Cấu trúc dự án
```text
stream-desk-ios/
├── StreamDeskIOS.exe              # Ứng dụng Rust độc lập duy nhất (~6 MB)
├── Cargo.toml                     # Cấu hình crate Rust
├── scripts/download-deps.ps1      # Tự tải cloudflared.exe & VDD-Control khi clone mới
├── src/
│   ├── main.rs                    # Entry point Windows GUI
│   ├── config.rs                  # Lưu cố định PIN, chế độ mạng & domain trong config.json
│   ├── tray.rs                    # Biểu tượng chạy ngầm Windows System Tray (Win32 native)
│   ├── win_capture.rs             # Win32 BitBlt BGRA + 48-tile 4:4:4 JPEG + SendInput
│   ├── server.rs                  # Server axum + Binary WebSocket pipeline 6 khung
│   ├── gui.rs                     # Giao diện Dark Mode egui + QR Code + VDD Control
│   └── web/
│       ├── index.html             # Client iOS 12+ (Canvas Delta + Stream Deck SVG)
│       └── icon.png               # Apple Touch Icon 180x180 cho iPad
└── docs/
    └── conversation-history/      # Lịch sử cuộc hội thoại Antigravity xây dựng dự án
```

## Biên dịch lại từ mã nguồn
```powershell
cargo build --release
Copy-Item target\release\StreamDeskIOS.exe StreamDeskIOS.exe -Force
```
