# StreamDesk

[![Windows Rust CI & WebKit Check](https://github.com/BenWork17/stream-desk-ios/actions/workflows/ci-windows-rust.yml/badge.svg)](https://github.com/BenWork17/stream-desk-ios/actions/workflows/ci-windows-rust.yml)
[![Build iOS 12 Companion IPA](https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-ios-ipa.yml/badge.svg)](https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-ios-ipa.yml)
[![Build Android Companion APK](https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-android-apk.yml/badge.svg)](https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-android-apk.yml)
[![GitHub Releases](https://img.shields.io/github/v/release/BenWork17/stream-desk-ios?include_prereleases&label=Releases)](https://github.com/BenWork17/stream-desk-ios/releases)

Bộ phần mềm biến iPad, iPhone và điện thoại hoặc máy tính bảng Android thành màn hình phụ 60-120 FPS kiêm bảng điều khiển Stream Deck cho Windows 10/11. Máy chủ Windows viết bằng Rust (phiên bản `6.2.1`, biên dịch thành một tệp `StreamDeskIOS.exe` khoảng 8,6 MB không cần runtime phụ trợ), hỗ trợ kết nối cáp USB độ trễ dưới 2 ms, mạng Wi-Fi nội bộ và đường hầm Internet.

<p align="center">
  <img src="docs/screenshots/ipad-dashboard-dark.png" alt="StreamDesk Studio Dashboard chế độ tối Obsidian trên iPad và trình duyệt Web" width="100%" />
  <br />
  <em>Giao diện iPad/Web Studio: đồng hồ, 4 biểu đồ hiệu năng laptop thời gian thực (CPU, RAM, GPU 30 mẫu và vòng tròn Pin), trình phát Cinema HD 1280x720 đủ khung và thanh phím ghim đáy.</em>
</p>

## Giao diện ứng dụng

### Ứng dụng Windows PC Studio

Ứng dụng máy tính dùng phong cách BankDash với hai chế độ Sáng (mặc định) và Tối (chuyển nhanh trên thanh tiêu đề), chia thành 4 màn hình chức năng: **Tổng quan**, **Tùy biến iPad**, **Bàn phím Deck** và **Hệ thống**.

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/pc-overview-light.png" alt="Windows PC Studio - Tab Tổng quan chế độ Sáng BankDash" />
      <br />
      <strong>Tổng quan (Chế độ Sáng BankDash)</strong>
      <br />
      <sub>Quản lý kết nối USB/Wi-Fi/Tunnel, trạng thái Apple usbmuxd và Android ADB, chọn màn hình và cấu hình H.264 Native.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/pc-overview-dark.png" alt="Windows PC Studio - Tab Tổng quan chế độ Tối Obsidian" />
      <br />
      <strong>Tổng quan (Chế độ Tối Obsidian)</strong>
      <br />
      <sub>Chuyển đổi giao diện Sáng/Tối tức thì từ thanh tiêu đề, giữ nguyên bố cục thẻ và thanh điều khiển Màn 3 ảo.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/pc-themes.png" alt="Windows PC Studio - Tab Tùy biến iPad" />
      <br />
      <strong>Tùy biến iPad &amp; Xem trước 4:3 trực tiếp</strong>
      <br />
      <sub>Chọn 6 chủ đề màu, 3 bố cục ngang (Studio 4:3, Tập trung Video, Trạm 8 phím), kiểu đồng hồ và 4 phím ghim đáy.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/pc-deck.png" alt="Windows PC Studio - Tab Bàn phím Deck 4x4" />
      <br />
      <strong>Bàn phím Deck 4x4 đa trang</strong>
      <br />
      <sub>Tùy chỉnh tối đa 8 trang phím 16 ô, gán nhanh trang web, phím tắt hệ thống, macro chuỗi lệnh, gõ nhanh văn bản hoặc ứng dụng.</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/pc-system.png" alt="Windows PC Studio - Tab Hệ thống" width="76%" />
      <br />
      <strong>Hệ thống &amp; Màn hình ảo thứ 3 (VDD)</strong>
      <br />
      <sub>Biểu đồ tải CPU/GPU 40 chu kỳ, chọn tần số quét Màn 3 ảo (60/120 Hz), gán cố định iGPU, bật/tắt MPO, mở tường lửa và xem nhật ký.</sub>
    </td>
  </tr>
</table>

### Bảng điều khiển iPad và trình duyệt Web

Giao diện Web nhúng trong `src/web/index.html` giữ tương thích cú pháp ES5 và CSS cho Safari iOS 12.5.8 WebKit trở lên, chạy mượt trên iPad đời cũ lẫn trình duyệt Chrome/Edge hiện đại.

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-dashboard-dark.png" alt="iPad Dashboard chế độ Tối Obsidian" />
      <br />
      <strong>Dashboard chế độ Tối (Obsidian Studio)</strong>
      <br />
      <sub>Đồ thị vùng 30 mẫu cho CPU, RAM, GPU, đồng hồ vòng tròn Pin và trình phát media nền ảnh HD 1280x720 không cắt khung.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-dashboard-light.png" alt="iPad Dashboard chế độ Sáng BankDash Light" />
      <br />
      <strong>Dashboard chế độ Sáng (BankDash Light)</strong>
      <br />
      <sub>Bảng màu sáng đồng bộ trực tiếp với Windows PC Studio, tự đổi màu nhấn theo ảnh bìa video đang phát.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-deck-16.png" alt="Stream Deck 16 phím 4x4 đa trang trên iPad" />
      <br />
      <strong>Stream Deck 16 phím (4x4 đa trang)</strong>
      <br />
      <sub>Vuốt ngang chuyển trang Dashboard và 16 phím, đèn trạng thái phản hồi trực tiếp cho tắt loa, tắt micro, media và Màn 3 ảo.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-mixer-drawer.png" alt="Bộ trộn âm lượng WASAPI theo ứng dụng trên iPad" />
      <br />
      <strong>Bộ trộn âm lượng WASAPI theo ứng dụng</strong>
      <br />
      <sub>Chỉnh âm lượng chính, tắt/mở micro mặc định và điều khiển thanh trượt âm thanh riêng từng ứng dụng Windows.</sub>
    </td>
  </tr>
</table>

## Tải bản phát hành sẵn

Bạn có thể tải cả ba gói biên dịch tự động tại [GitHub Releases](https://github.com/BenWork17/stream-desk-ios/releases):

| Gói cài đặt | Thiết bị hỗ trợ | Kênh phát hành |
|---|---|---|
| `StreamDeskIOS.exe` (~8,6 MB) | Windows 10/11 64-bit | [Release `windows-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/windows-latest) |
| `StreamDesk-iOS12.ipa` (~153 KB) | iPhone / iPad arm64 từ iOS 12.0 trở lên (gồm iPad Air 1 iOS 12.5.8) | [Release `ios-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/ios-latest) |
| `StreamDesk-Android.apk` (~128 KB) | Điện thoại / máy tính bảng Android 7.0 đến 15 (`minSdk 24`, `targetSdk 35`) | [Release `android-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/android-latest) |

## Cài đặt và kết nối

### Chuẩn bị máy chủ Windows

1. Nếu mới clone mã nguồn, bạn chạy một lần lệnh tải công cụ phụ trợ (`cloudflared.exe` và bộ điều khiển màn hình ảo VDD):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\download-deps.ps1
   ```
2. Mở `StreamDeskIOS.exe`. Chương trình tự tạo mã PIN 6 chữ số cố định cùng muối băm phiên trong `config.json`.
3. Bấm nút **Mở Tường lửa** trong tab **Tổng quan** khi dùng Wi-Fi nội bộ để mở TCP `8585`, TCP `8587` và UDP `8588`.

### Kết nối iPhone và iPad (USB hoặc Wi-Fi)

1. Cài **iTunes** hoặc **Apple Devices** trên Windows để kích hoạt `Apple Mobile Device Service` (`usbmuxd` trên `127.0.0.1:27015`).
2. Cài `StreamDesk-iOS12.ipa` lên iPhone/iPad bằng Sideloadly, AltStore hoặc SideStore.
3. Cắm cáp USB Type-C/Lightning rồi mở ứng dụng StreamDesk để nhận luồng H.264 trực tiếp không cần nhập PIN. Nếu dùng Wi-Fi, chọn máy Windows từ danh sách quét LAN UDP `8588` rồi nhập mã PIN để truyền H.264 qua giao thức `SDVID02`.

### Kết nối Android (USB ADB hoặc Wi-Fi)

1. Bật **Gỡ lỗi USB (USB Debugging)** trên Android và cài `StreamDesk-Android.apk`.
2. Cắm cáp USB vào máy tính: `StreamDeskIOS.exe` kết nối trực tiếp tới ADB daemon trên `127.0.0.1:5037` để tự ánh xạ cổng `adb reverse` (`8585` và `8587`), hoặc kết nối qua Wi-Fi cùng mạng LAN.
3. Nếu không cài APK, bạn vẫn mở được trình duyệt Chrome Android tới `http://127.0.0.1:8585` (qua `adb reverse`) để xem luồng H.264 60 FPS bằng WebCodecs `VideoDecoder`.

## Khả năng chính của hệ thống

### Đường truyền màn hình phụ H.264 và WebCodecs

Máy chủ chụp màn hình ảo thứ 3 bằng `Windows.Graphics.Capture` trên cùng bộ điều hợp GPU với mức ưu tiên DWM thấp (`-7`) để giữ ổn định tần số quét màn hình chính, sau đó phát một luồng nén phần cứng dùng chung qua `H264Broadcaster` tới cả ứng dụng gốc (`:8587`) lẫn trình duyệt WebCodecs (`/ws-h264`). Bộ mã hóa chọn `h264_d3d12va` (QVBR trên NVIDIA, VBR trên GPU khác) hoặc `h264_amf` (`vbr_peak` trên AMD) với chu kỳ GOP dài (`600` khung) nhằm hạn chế mờ định kỳ, kèm nhánh dự phòng Smart Delta JPEG 4:4:4 cho Safari iOS 12.

### Trải nghiệm điều khiển và tối ưu tài nguyên

- **Ngủ khay hệ thống 0% CPU**: Khi đóng cửa sổ hoặc bấm **Ẩn khay**, toàn bộ vòng lặp vẽ giao diện và thăm dò thông số dừng hoàn toàn nếu không có thiết bị kết nối.
- **Giám sát và giải trí trên Dashboard**: Hiển thị đồng hồ, 4 biểu đồ hiệu năng laptop thời gian thực (sóng vùng 30 mẫu cho CPU, RAM, GPU và đồng hồ vòng tròn cho Pin) cùng trình phát media đồng bộ WinRT GSMTC. Khi nguồn ảnh mặc định bị mờ (nhỏ hơn 720x400), máy chủ tự tìm ảnh gốc `1280x720` trên YouTube, đối chiếu màu 16x9 với khung GSMTC rồi hiển thị đủ khung kèm nền mờ đồng bộ.
- **Công cụ điều khiển mở rộng**: Hỗ trợ tối đa 8 trang phím 4x4, macro chuỗi lệnh (`macro:...;wait:...`), gõ nhanh văn bản (`text:...`), bộ trộn âm lượng từng ứng dụng (WASAPI), đồng bộ clipboard 2 chiều, chế độ Trackpad kết hợp Pinch-to-Zoom 4x và trình đẩy cửa sổ Windows sang màn hình phụ.

### Cơ chế bảo mật

- **Chống Cross-Site WebSocket Hijacking (CSWSH)**: Máy chủ kiểm tra header `Origin` trên `/ws`, `/ws-h264` và các route `POST` thay đổi trạng thái.
- **Xác thực PIN và chống dò mật khẩu**: So sánh thời gian hằng trên mã PIN, giới hạn 5 lần sai khóa 30 giây trên cả `POST /api/auth` lẫn tham số `?pin=`. Máy chủ chỉ đọc `CF-Connecting-IP` và `X-Forwarded-For` khi kết nối TCP đến từ loopback (qua proxy `cloudflared`/`ngrok`), ngăn giả mạo IP từ mạng LAN, đồng thời giới hạn trần 2048 địa chỉ trong bộ đếm lỗi.
- **Phiên cookie và thực thi an toàn**: Phiên đăng nhập lưu trong cookie `sd_session` với cờ `HttpOnly`, `SameSite=Lax` (thêm `Secure` khi chạy qua HTTPS/Tunnel). Các lệnh `open:` không phải URL HTTP/HTTPS từ xa chỉ chạy nếu khớp danh sách cho phép hoặc đã được cấu hình cục bộ trên Windows. Bộ tải ảnh bìa HD giới hạn chỉ gọi hai tiền tố HTTPS hợp lệ (`youtube.com`, `i.ytimg.com`) kèm trần dung lượng 2 MiB và thời gian hết hạn cache âm 60 giây.

## Cấu trúc mã nguồn

```text
stream-desk-ios/
├── Cargo.toml                         # Cấu hình crate Rust v6.2.1 (Thin LTO)
├── .github/
│   ├── dependabot.yml                 # Tự động mở PR cập nhật cargo, gradle và github-actions
│   ├── PULL_REQUEST_TEMPLATE.md       # Checklist kiểm tra trước khi review PR
│   ├── ISSUE_TEMPLATE/                # Biểu mẫu báo lỗi và đề xuất tính năng
│   └── workflows/
│       ├── ci-windows-rust.yml        # CI Windows: verify_ios12_web.py, test, clippy, release
│       ├── build-ios-ipa.yml          # CI macOS: biên dịch StreamDesk-iOS12.ipa (PR & Release)
│       └── build-android-apk.yml      # CI Ubuntu: biên dịch StreamDesk-Android.apk (PR & Release)
├── docs/
│   └── screenshots/                   # Ảnh chụp giao diện Windows PC Studio và iPad/Web Studio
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
│       └── icon.png                   # Biểu tượng ứng dụng 180x180
├── ios-app/                           # Ứng dụng Objective-C iOS 12.0+ (AVSampleBufferDisplayLayer/Renderer)
└── android-app/                       # Ứng dụng Kotlin Android 7-15 (MediaCodec SurfaceView + WebView)
```

## Biên dịch và kiểm thử

1. Chạy bộ kiểm định tương thích WebKit iOS 12.5.8:
   ```powershell
   python .\scripts\verify_ios12_web.py --self-test
   ```
2. Chạy toàn bộ 26 unit test Rust và kiểm tra lint tĩnh:
   ```powershell
   cargo test --all-targets
   cargo clippy --all-targets -- -D warnings
   ```
3. Biên dịch bản phát hành Windows và chạy 12 bước tự kiểm tra hệ thống:
   ```powershell
   cargo build --release
   Start-Process -FilePath .\target\release\StreamDeskIOS.exe -ArgumentList "--self-test" -Wait -PassThru
   ```
4. Chụp mới toàn bộ 6 ảnh màn hình Windows PC Studio vào một thư mục bất kỳ (dùng cho QA giao diện):
   ```powershell
   Start-Process -FilePath .\target\release\StreamDeskIOS.exe -ArgumentList @("--screenshot-tabs", ".\tmp-shots") -Wait -PassThru
   ```
