# StreamDesk (v6.2.1)

StreamDesk là bộ phần mềm biến iPad, iPhone và điện thoại hoặc máy tính bảng Android thành màn hình phụ 60-120 FPS kiêm bảng điều khiển Stream Deck cho máy tính Windows 10/11. Máy chủ Windows viết bằng Rust (biên dịch ra một tệp `StreamDeskIOS.exe` khoảng 8,6 MB, không cần runtime phụ trợ), kết nối trực tiếp qua cáp USB (độ trễ dưới 2 ms) hoặc mạng Wi-Fi cục bộ và đường hầm Internet.

## Tải bản phát hành sẵn

Tải cả ba gói biên dịch tự động tại mục [GitHub Releases](https://github.com/BenWork17/stream-desk-ios/releases):

| Gói cài đặt | Thiết bị hỗ trợ | Kênh phát hành |
|---|---|---|
| `StreamDeskIOS.exe` (~8,6 MB) | Windows 10/11 64-bit | Release `windows-latest` |
| `StreamDesk-iOS12.ipa` (~153 KB) | iPhone / iPad arm64 từ iOS 12.0 trở lên (gồm iPad Air 1 iOS 12.5.8) | Release `ios-latest` |
| `StreamDesk-Android.apk` (~128 KB) | Điện thoại / máy tính bảng Android 7.0 đến 15 (`minSdk 24`, `targetSdk 35`) | Release `android-latest` |

## Cài đặt và kết nối

### Chuẩn bị máy chủ Windows

1. Nếu clone mới từ mã nguồn, chạy một lần lệnh tải công cụ phụ trợ (`cloudflared.exe` và bộ điều khiển màn hình ảo VDD):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\download-deps.ps1
   ```
2. Mở `StreamDeskIOS.exe`. Ứng dụng tự sinh mã PIN 6 chữ số cố định cùng muối băm phiên trong `config.json`.
3. Bấm nút **Mở Tường lửa** trong tab **Tổng quan** nếu dùng chế độ Wi-Fi cục bộ (mở TCP `8585`, TCP `8587` và UDP `8588`).

### Kết nối iPhone và iPad (USB hoặc Wi-Fi)

1. Đảm bảo Windows đã cài **iTunes** hoặc **Apple Devices** để chạy `Apple Mobile Device Service` (`usbmuxd` trên `127.0.0.1:27015`).
2. Cài `StreamDesk-iOS12.ipa` lên iPhone/iPad bằng Sideloadly, AltStore hoặc SideStore.
3. Cắm cáp USB Type-C/Lightning rồi mở ứng dụng StreamDesk trên thiết bị để nhận luồng H.264 trực tiếp không cần nhập PIN, hoặc chọn máy PC từ danh sách quét LAN UDP `8588` rồi nhập mã PIN để truyền H.264 qua Wi-Fi (`SDVID02`).

### Kết nối Android (USB ADB hoặc Wi-Fi)

1. Bật **Gỡ lỗi USB (USB Debugging)** trên Android và cài `StreamDesk-Android.apk`.
2. Cắm cáp USB vào máy tính: `StreamDeskIOS.exe` giao tiếp trực tiếp với ADB daemon trên `127.0.0.1:5037` để tự ánh xạ cổng `adb reverse` (`8585` và `8587`), hoặc kết nối qua Wi-Fi cùng mạng LAN.
3. Không cần cài APK vẫn có thể mở trình duyệt Chrome Android tới `http://127.0.0.1:8585` (qua `adb reverse`) để nhận luồng H.264 60 FPS qua WebCodecs `VideoDecoder`.

## Khả năng chính của hệ thống

### Đường truyền màn hình phụ H.264 và WebCodecs

Máy chủ chụp màn hình ảo thứ 3 bằng `Windows.Graphics.Capture` trên cùng bộ điều hợp GPU ưu tiên thấp (`-7`) nhằm giữ mượt tần số quét màn hình chính, sau đó phân phối một luồng nén phần cứng duy nhất qua `H264Broadcaster` tới cả ứng dụng gốc (`:8587`) và trình duyệt WebCodecs (`/ws-h264`). Hệ thống chọn `h264_d3d12va` (QVBR trên NVIDIA, VBR trên GPU khác) hoặc `h264_amf` (`vbr_peak` trên AMD) với chu kỳ GOP dài (`600` khung) để tránh giật mờ định kỳ, kèm đường dự phòng Smart Delta JPEG 4:4:4 cho Safari iOS 12.

### Giao diện Windows PC Studio và Dashboard iPad/Web

Ứng dụng máy tính dùng giao diện BankDash (chế độ Sáng làm mặc định, có nút chuyển nhanh Sáng/Tối trên thanh tiêu đề) gồm 4 tab: **Tổng quan**, **Tùy biến iPad**, **Bàn phím Deck** và **Hệ thống**. Khi đóng cửa sổ hoặc bấm **Ẩn khay**, toàn bộ luồng giao diện và theo dõi thông số ngừng làm mới ở mức 0% CPU khi không có thiết bị kết nối.

Giao diện Web nhúng trong `src/web/index.html` giữ tương thích cú pháp ES5 và CSS cho iOS 12.5.8 WebKit, gồm 2 trang vuốt ngang:
- Trang Dashboard hiển thị đồng hồ, 4 biểu đồ hiệu năng laptop thời gian thực (sóng vùng 30 mẫu cho CPU, RAM, GPU và đồng hồ vòng tròn cho Pin), khối điều khiển media nền video độ phân giải cao `1280×720` đủ khung (tự lấy ảnh gốc từ YouTube đối chiếu màu 16×9 với GSMTC) và thanh phím ghim đáy.
- Trang Stream Deck hỗ trợ tối đa 8 trang phím 4×4, macro chuỗi lệnh (`macro:...;wait:...`), gõ nhanh văn bản (`text:...`), phím phản hồi trạng thái (tắt loa, tắt micro, phát/dừng, màn 3 ảo), bộ trộn âm lượng từng ứng dụng (WASAPI), đồng bộ clipboard 2 chiều, chế độ Trackpad + Pinch-to-Zoom 4×, và trình đẩy cửa sổ Windows thẳng sang màn hình phụ.

### Cơ chế bảo mật

Máy chủ kiểm tra header `Origin` trên `/ws`, `/ws-h264` và các route `POST` thay đổi trạng thái để chặn Cross-Site WebSocket Hijacking từ trang web ngoài. Xác thực PIN áp dụng so sánh thời gian hằng, giới hạn 5 lần sai khóa 30 giây trên cả `POST /api/auth` lẫn tham số `?pin=`, và phát cookie phiên `sd_session` có cờ `HttpOnly`, `SameSite=Lax` (kèm `Secure` khi đi qua HTTPS/Tunnel). Các lệnh `open:` không phải URL HTTP/HTTPS từ xa chỉ chạy nếu khớp danh sách an toàn hoặc đã được cấu hình cục bộ trên máy chủ.

## Cấu trúc mã nguồn

```text
stream-desk-ios/
├── Cargo.toml                         # Cấu hình crate Rust v6.2.1 (Thin LTO)
├── .github/workflows/
│   ├── ci-windows-rust.yml            # CI Windows: verify_ios12_web.py, cargo test, build release
│   ├── build-ios-ipa.yml              # CI macOS: biên dịch StreamDesk-iOS12.ipa & đăng Release
│   └── build-android-apk.yml          # CI Ubuntu: biên dịch StreamDesk-Android.apk & đăng Release
├── scripts/
│   ├── download-deps.ps1              # Tải cloudflared.exe và VDD-Control
│   └── verify_ios12_web.py            # Kiểm định cú pháp ES5/CSS tương thích iOS 12.5.8 WebKit
├── src/
│   ├── main.rs                        # Điểm khởi chạy GUI, --self-test và --screenshot-tabs
│   ├── config.rs                      # Lưu nguyên tử config.json, muối băm SHA-256, multi-page deck
│   ├── server.rs                      # Máy chủ Axum HTTP/WS/WebCodecs, xác thực & kiểm tra Origin
│   ├── telemetry.rs                   # Đọc CPU/RAM/GPU/Pin 30 mẫu, GSMTC & nâng cấp ảnh bìa HD
│   ├── audio.rs                       # Bộ trộn âm thanh WASAPI theo ứng dụng và tắt micro
│   ├── clipboard.rs                   # Đồng bộ clipboard 2 chiều UTF-16 với RAII guard
│   ├── usb_mux.rs                     # Giao thức Apple usbmuxd (127.0.0.1:27015)
│   ├── usb_video.rs                   # H264Broadcaster, TCP :8587 (SDVID01/02) & UDP :8588
│   ├── wgc_capture.rs                 # Chụp màn hình Windows.Graphics.Capture ưu tiên GPU thấp
│   ├── adb_bridge.rs                  # Giao thức ADB daemon (127.0.0.1:5037) tự chạy adb reverse
│   ├── tray.rs                        # Biểu tượng khay hệ thống Windows Win32
│   ├── ui_theme.rs                    # Hệ thống giao diện BankDash & bộ dựng mesh bo góc khử răng cưa
│   ├── gui/                           # Ứng dụng PC Studio tách theo tab (mod, connect, themes, buttons, system)
│   ├── win_capture/                   # GDI capture, nhập liệu FIFO, quản lý cửa sổ & VDD (RAII handles)
│   └── web/
│       ├── index.html                 # Ứng dụng Web/iPad (ES5/CSS an toàn cho iOS 12.5.8+)
│       └── icon.png                   # Biểu tượng ứng dụng 180×180
├── ios-app/                           # Ứng dụng Objective-C iOS 12.0+ (AVSampleBufferDisplayLayer/Renderer)
└── android-app/                       # Ứng dụng Kotlin Android 7-15 (MediaCodec SurfaceView + WebView)
```

## Biên dịch và kiểm thử

1. Chạy bộ kiểm định tương thích WebKit iOS 12.5.8:
   ```powershell
   python .\scripts\verify_ios12_web.py --self-test
   ```
2. Chạy toàn bộ unit test Rust và kiểm tra lint tĩnh:
   ```powershell
   cargo test --all-targets
   cargo clippy --all-targets
   ```
3. Biên dịch bản phát hành Windows và chạy 12 bước tự kiểm tra hệ thống:
   ```powershell
   cargo build --release
   Start-Process -FilePath .\target\release\StreamDeskIOS.exe -ArgumentList "--self-test" -Wait -PassThru
   ```
