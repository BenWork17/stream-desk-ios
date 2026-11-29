# StreamDesk iOS (Rust Native v3.1)

Ứng dụng Windows viết hoàn toàn bằng **Rust**, đóng gói thành **1 file `StreamDeskIOS.exe` duy nhất (~6 MB)** (không cần Python, không hiện cửa sổ CMD đen, chạy ngầm gọn dưới khay hệ thống Windows), biến **iPad (kể cả iPad Air 1 chạy iOS 12.5.8)** hoặc điện thoại thành **Màn hình phụ mở rộng 4:4:4 Retina** kiêm **Dashboard thông số Laptop & Stream Deck 2 trang vuốt ngang**, hỗ trợ cả **cáp trực tiếp Type-C to Lightning (< 2 ms, không cần mạng)** lẫn **Wi-Fi / Cloudflare Tunnel**!

## Kết nối trực tiếp qua cáp Type-C to Lightning (v3.1)
1. Đảm bảo Windows đã cài **iTunes** hoặc **Apple Devices** (có sẵn `Apple Mobile Device Service`).
2. Tải file **`StreamDesk-iOS12.ipa`** từ mục [GitHub Releases](https://github.com/BenWork17/stream-desk-ios/releases) (tự động build sẵn trên macOS cho iOS 12.0+, gồm iPad Air 1) và cài lên iPad bằng **Sideloadly**.
3. Cắm cáp **Type-C to Lightning** giữa PC và iPad ➔ mở **`StreamDeskIOS.exe`** (chọn chế độ **Cáp USB (Lightning)** hoặc bất kỳ chế độ nào) ➔ mở app **StreamDesk** trên iPad là tự kết nối tức thì không cần nhập PIN!
   * *(Với iPhone / iPad bản có SIM: bật Điểm truy cập cá nhân qua USB là `StreamDeskIOS.exe` cũng tự nhận link USB Safari không cần cài `.ipa`.)*

## Cài đặt & Chạy nhanh
1. Nếu vừa clone repo mới từ GitHub, chạy 1 lần script tải bộ công cụ phụ trợ (`cloudflared.exe` & `VDD Control`):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\download-deps.ps1
   ```
2. Nhấp đúp **`StreamDeskIOS.exe`** tại thư mục gốc để chạy.

## Tính năng nổi bật (v3.0)
* **Stream Deck 2 trang vuốt ngang trên iPad / Mobile:**
  * **Trang 1 — Dashboard (mở mặc định khi vào Stream Deck):** Hiển thị đồng hồ lớn kèm ngày tháng tiếng Việt, **thông số trực tiếp của laptop** (CPU %, RAM đang dùng / tổng GB, Pin & trạng thái sạc, thời gian hoạt động), và **trình phát nhạc hiện tại** (tự nhận diện Spotify, Edge, Chrome, YouTube… qua Windows GSMTC) kèm **3 nút Bài trước / Phát-Dừng / Qua bài** cùng thanh âm lượng nhanh.
  * **Lướt sang phải ➔ Trang 2 — Stream Deck 16 phím:** Bàn phím điều khiển máy tính với bộ 22 biểu tượng SVG đồng bộ, tùy chỉnh trực tiếp từ Windows.
* **Studio giao diện Windows thiết kế lại hoàn toàn:**
  * Bố cục **Studio Workbench** với thanh điều hướng bên trái (4 mục: *Kết nối & Màn hình*, *Giao diện Mobile*, *Tùy chỉnh nút*, *Hệ thống & Màn ảo*) kèm bảng theo dõi thông số laptop trực tiếp.
  * **Chọn Theme trên Windows — Đổi tức thì trên Mobile:** 6 bộ giao diện tinh chỉnh (*Obsidian Studio*, *Midnight Cobalt*, *Daylight Paper* sáng, *Forest Console*, *Rose Quartz*, *Amber Terminal*), xem trước trực tiếp khung iPad ngay trên app Windows và tùy chọn đồng bộ theme cho cả app Windows.
  * **Trình tùy chỉnh 16 nút Stream Deck:** Bấm trực tiếp từng ô để đổi tên, chú thích, biểu tượng, màu điểm nhấn và gán hành động (21 phím tắt có sẵn, tổ hợp phím tự nhập `hotkey:CTRL+SHIFT+T`, hoặc mở ứng dụng/web `open:https://...`) — tự động lưu `config.json` và đồng bộ tức thì sang iPad qua WebSocket.
* **Thu gọn chạy ngầm dưới khay hệ thống (System Tray):** Bấm **`✕`** hoặc **`Ẩn chạy ngầm`** để ẩn gọn khỏi màn hình và Taskbar mà **không ngắt kết nối iPad**.
* **Chế độ `Siêu nét Max 4:4:4` (Retina 2K • 120Hz Engine):** Lấy mẫu màu `4:4:4` không nén màu giữ chữ nhỏ sắc nét, hỗ trợ độ phân giải gốc `2048 × 1536` cho iPad Air 1.
* **Ghim Màn hình chính iPad 1 lần dùng vĩnh viễn:** Lưu cố định mã PIN 6 số trong `config.json`, hỗ trợ `LAN (.local)`, `ngrok Tĩnh`, `Cloudflare Domain cố định` và `Cloudflare nhanh`.

## Cấu trúc dự án
```text
stream-desk-ios/
├── StreamDeskIOS.exe              # Ứng dụng Rust độc lập duy nhất (~6 MB)
├── Cargo.toml                     # Cấu hình crate Rust v3.0
├── scripts/download-deps.ps1      # Tự tải cloudflared.exe & VDD-Control khi clone mới
├── src/
│   ├── main.rs                    # Entry point Windows GUI & --self-test
│   ├── config.rs                  # Lưu cố định PIN, Theme, 16 nút tùy chỉnh & chế độ mạng
│   ├── telemetry.rs               # Đọc CPU/RAM/Pin Win32 & bài nhạc đang phát (GSMTC)
│   ├── tray.rs                    # Biểu tượng chạy ngầm Windows System Tray (Win32 native)
│   ├── win_capture.rs             # Win32 BitBlt BGRA + 48-tile 4:4:4 JPEG + SendInput/Hotkey
│   ├── server.rs                  # Server axum + WebSocket broadcast live (Video, Theme, Telemetry)
│   ├── gui.rs                     # Giao diện Studio Workbench (Theme Studio + Button Customizer)
│   └── web/
│       ├── index.html             # Client iOS 12+ (Canvas Delta + 2-page Swipeable Dashboard/Deck)
│       └── icon.png               # Apple Touch Icon 180x180 cho iPad
└── docs/
    └── conversation-history/      # Lịch sử cuộc hội thoại Antigravity xây dựng dự án
```

## Biên dịch lại từ mã nguồn
```powershell
cargo build --release
Copy-Item target\release\StreamDeskIOS.exe StreamDeskIOS.exe -Force
```
