<div align="center">
  <img src="src/web/icon.png" alt="Logo StreamDesk" width="84" height="84" />
  <h1>StreamDesk</h1>
  <p>
    <strong>Biến iPad, iPhone và Android thành màn hình phụ 60-120 FPS kiêm bảng điều khiển Stream Deck cho Windows 10/11.</strong>
  </p>
  <p>
    Máy chủ Windows viết thuần Rust (một tệp thực thi khoảng 8,6 MB, không cần runtime phụ trợ), truyền H.264 phần cứng qua cáp USB độ trễ dưới 2 ms, Wi-Fi nội bộ hoặc trình duyệt WebCodecs.
  </p>

  <p>
    <a href="https://github.com/BenWork17/stream-desk-ios/actions/workflows/ci-windows-rust.yml"><img src="https://github.com/BenWork17/stream-desk-ios/actions/workflows/ci-windows-rust.yml/badge.svg" alt="Windows Rust CI & WebKit Check" /></a>
    <a href="https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-ios-ipa.yml"><img src="https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-ios-ipa.yml/badge.svg" alt="Build iOS 12 Companion IPA" /></a>
    <a href="https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-android-apk.yml"><img src="https://github.com/BenWork17/stream-desk-ios/actions/workflows/build-android-apk.yml/badge.svg" alt="Build Android Companion APK" /></a>
    <a href="https://github.com/BenWork17/stream-desk-ios/releases"><img src="https://img.shields.io/github/v/release/BenWork17/stream-desk-ios?include_prereleases&label=Releases" alt="GitHub Releases" /></a>
    <img src="https://img.shields.io/badge/Windows-10%2F11%20x64-0078D6?logo=windows&logoColor=white" alt="Windows 10/11 x64" />
    <img src="https://img.shields.io/badge/Rust-2021%20Edition-DEA584?logo=rust&logoColor=black" alt="Rust 2021" />
  </p>

  <p>
    <a href="#tính-năng-chính">Tính năng</a> ·
    <a href="#giao-diện-ứng-dụng">Giao diện</a> ·
    <a href="#cài-đặt-nhanh">Cài đặt nhanh</a> ·
    <a href="#kiến-trúc-hệ-thống">Kiến trúc</a> ·
    <a href="#cơ-chế-bảo-mật">Bảo mật</a> ·
    <a href="#biên-dịch-và-kiểm-thử">Phát triển</a> ·
    <a href="#khắc-phục-sự-cố">Sự cố</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/ipad-dashboard-dark.png" alt="Giao diện StreamDesk Studio Dashboard chế độ Tối trên iPad và Web" width="100%" />
  <br />
  <em>StreamDesk Studio trên iPad và trình duyệt Web: đồng hồ thời gian thực, 4 biểu đồ hiệu năng laptop (30 mẫu CPU/RAM/GPU và đồng hồ vòng tròn Pin), trình phát Cinema HD 1280x720 đủ khung và thanh phím ghim đáy.</em>
</p>

---

## Tính năng chính

StreamDesk kết hợp máy chủ Windows gọn nhẹ (Rust + `eframe`/`egui` + Axum) với ứng dụng đồng hành gốc cho iOS, Android và trình duyệt Web nhúng tương thích ngược Safari iOS 12.5.8:

- **Màn hình phụ H.264 phần cứng 60-120 FPS**: Chụp màn hình ảo thứ 3 qua `Windows.Graphics.Capture` ở mức ưu tiên GPU thấp (`-7`) để tránh tụt khung hình màn hình chính, sau đó phát luồng nén phần cứng dùng chung (`H264Broadcaster`) qua `h264_d3d12va` (NVIDIA QVBR / VBR) hoặc `h264_amf` (`vbr_peak` trên AMD) với chu kỳ GOP dài `600` khung.
- **Đa đường truyền, độ trễ thấp**: Hỗ trợ cáp USB iPhone/iPad (`usbmuxd`), cáp USB Android (`adb reverse`), Wi-Fi LAN có tự quét máy chủ qua UDP `8588`, và truy cập từ xa qua Cloudflare Tunnel / ngrok.
- **Bảng điều khiển Stream Deck và Dashboard trực quan**: Tối đa 8 trang phím 4x4, hỗ trợ macro chuỗi lệnh (`macro:...;wait:...`), gõ nhanh văn bản (`text:...`), phím phản hồi trạng thái (tắt loa, tắt micro, phát/dừng, Màn 3 ảo), bộ trộn âm lượng từng ứng dụng Windows (WASAPI), đồng bộ clipboard 2 chiều, Trackpad kết hợp Pinch-to-Zoom 4x và quản lý đẩy cửa sổ sang màn hình phụ.
- **Trình phát Media HD và biểu đồ hiệu năng**: Đọc WinRT GSMTC trực tiếp trong tiến trình (không chạy PowerShell nền), tự nâng cấp ảnh bìa độ phân giải thấp lên ảnh gốc `1280x720` từ YouTube có đối chiếu màu 16x9, hiển thị sóng vùng 30 mẫu cho CPU, RAM, GPU và đồng hồ vòng tròn cho Pin.
- **Ngủ khay hệ thống 0% CPU**: Khi thu gọn xuống khay hệ thống Windows và không có thiết bị kết nối, toàn bộ vòng lặp vẽ giao diện, đo thông số và theo dõi media chuyển sang trạng thái chờ sự kiện ở mức 0% CPU.

### Ma trận thiết bị và đường truyền

| Ứng dụng / Trình duyệt | Nền tảng tối thiểu | Đường truyền hỗ trợ | Bộ giải mã hình ảnh | Hỗ trợ Stream Deck |
|---|---|---|---|---|
| **StreamDesk iOS App** (`StreamDesk-iOS12.ipa`) | iOS / iPadOS 12.0+ (arm64, gồm iPad Air 1) | USB (`usbmuxd`) & Wi-Fi LAN (`SDVID02`) | Phần cứng `AVSampleBufferDisplayLayer` / Renderer | Tích hợp `WKWebView` + cử chỉ chạm / Apple Pencil |
| **StreamDesk Android App** (`StreamDesk-Android.apk`) | Android 7.0 - 15 (`minSdk 24`, `targetSdk 35`) | USB (`adb reverse`) & Wi-Fi LAN (`SDVID02`) | Phần cứng `MediaCodec` trực tiếp lên `SurfaceView` | Tích hợp `WebView` + S Pen / Stylus / Trackpad |
| **Chrome / Edge / Safari mới** | Desktop, Android, iPadOS hiện đại | USB (`adb reverse`), Wi-Fi LAN, HTTPS Tunnel | WebCodecs `VideoDecoder` (`/ws-h264`) | Đầy đủ Dashboard + 16 phím + Mixer + Clipboard |
| **Safari iOS 12.5.8 WebKit** | iPad / iPhone đời cũ không cài IPA | Wi-Fi LAN hoặc HTTPS Tunnel | Smart Delta JPEG 4:4:4 (`/ws`) | Đầy đủ (100% cú pháp ES5/CSS được kiểm định tự động) |

---

## Giao diện ứng dụng

### Windows PC Studio

Ứng dụng máy tính dùng hệ giao diện BankDash với chế độ Sáng (mặc định) và Tối (chuyển nhanh trên thanh tiêu đề), chia thành 4 khu vực: **Tổng quan**, **Tùy biến iPad**, **Bàn phím Deck** và **Hệ thống**.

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
      <strong>Tùy biến iPad và xem trước 4:3 trực tiếp</strong>
      <br />
      <sub>6 chủ đề màu, 3 bố cục ngang (Studio 4:3, Tập trung Video, Trạm 8 phím), kiểu đồng hồ và 4 phím ghim đáy.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/pc-deck.png" alt="Windows PC Studio - Tab Bàn phím Deck 4x4" />
      <br />
      <strong>Bàn phím Deck 4x4 đa trang</strong>
      <br />
      <sub>Tùy chỉnh tối đa 8 trang phím 16 ô: gán trang web, phím tắt, macro chuỗi lệnh, gõ nhanh văn bản hoặc ứng dụng.</sub>
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <img src="docs/screenshots/pc-system.png" alt="Windows PC Studio - Tab Hệ thống" width="76%" />
      <br />
      <strong>Hệ thống và màn hình ảo thứ 3 (VDD)</strong>
      <br />
      <sub>Biểu đồ tải CPU/GPU 40 chu kỳ, chọn tần số quét Màn 3 ảo (60/120 Hz), gán cố định iGPU, bật/tắt MPO, mở tường lửa và nhật ký.</sub>
    </td>
  </tr>
</table>

### Bảng điều khiển iPad và trình duyệt Web

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-dashboard-dark.png" alt="iPad Dashboard chế độ Tối Obsidian" />
      <br />
      <strong>Dashboard chế độ Tối (Obsidian Studio)</strong>
      <br />
      <sub>Đồ thị vùng 30 mẫu CPU/RAM/GPU, đồng hồ vòng tròn Pin và trình phát media nền ảnh HD 1280x720 không cắt khung.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-dashboard-light.png" alt="iPad Dashboard chế độ Sáng BankDash Light" />
      <br />
      <strong>Dashboard chế độ Sáng (BankDash Light)</strong>
      <br />
      <sub>Đồng bộ bảng màu sáng với PC Studio và tự đổi màu nhấn theo ảnh bìa video đang phát trên Windows.</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-deck-16.png" alt="Stream Deck 16 phím 4x4 đa trang trên iPad" />
      <br />
      <strong>Stream Deck 16 phím (4x4 đa trang)</strong>
      <br />
      <sub>Vuốt ngang chuyển trang Dashboard và 16 phím, đèn trạng thái phản hồi trực tiếp cho loa, micro, media và Màn 3 ảo.</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/screenshots/ipad-mixer-drawer.png" alt="Bộ trộn âm lượng WASAPI theo ứng dụng trên iPad" />
      <br />
      <strong>Bộ trộn âm lượng WASAPI theo ứng dụng</strong>
      <br />
      <sub>Chỉnh âm lượng chính, tắt/mở micro mặc định và điều khiển thanh trượt âm thanh riêng cho từng ứng dụng Windows.</sub>
    </td>
  </tr>
</table>

---

## Cài đặt nhanh

### 1. Tải bản phát hành sẵn

Tải ba gói biên dịch tự động từ GitHub Actions tại mục [GitHub Releases](https://github.com/BenWork17/stream-desk-ios/releases):

| Gói cài đặt | Phiên bản | Thiết bị hỗ trợ | Kênh tải |
|---|---|---|---|
| `StreamDeskIOS.exe` (~8,6 MB) | `6.2.1` | Windows 10/11 64-bit | [Release `windows-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/windows-latest) |
| `StreamDesk-iOS12.ipa` (~153 KB) | `6.2.1` | iPhone / iPad arm64 từ iOS 12.0 trở lên | [Release `ios-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/ios-latest) |
| `StreamDesk-Android.apk` (~128 KB) | `6.2.1` | Android 7.0 đến 15 (`minSdk 24`, `targetSdk 35`) | [Release `android-latest`](https://github.com/BenWork17/stream-desk-ios/releases/tag/android-latest) |

### 2. Chuẩn bị máy chủ Windows

1. Nếu clone từ mã nguồn, chạy một lần lệnh tải công cụ phụ trợ (`cloudflared.exe` và bộ điều khiển màn hình ảo VDD):
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\download-deps.ps1
   ```
2. Đảm bảo máy có `ffmpeg.exe` (đặt tại `bin\ffmpeg.exe`, trong `PATH`, hoặc cài qua WinGet `Gyan.FFmpeg`) để bật nén H.264 phần cứng.
3. Mở `StreamDeskIOS.exe`. Chương trình tự tạo mã PIN 6 chữ số cùng muối băm phiên trong `config.json`.
4. Bấm nút **Mở Tường lửa** trong tab **Tổng quan** nếu sử dụng Wi-Fi nội bộ (mở TCP `8585`, TCP `8587` và UDP `8588`).

### 3. Kết nối thiết bị phụ

- **iPhone / iPad (USB hoặc Wi-Fi)**:
  1. Cài **iTunes** hoặc **Apple Devices** trên Windows để kích hoạt `Apple Mobile Device Service` (`usbmuxd` trên `127.0.0.1:27015`).
  2. Cài `StreamDesk-iOS12.ipa` bằng Sideloadly, AltStore hoặc SideStore.
  3. Cắm cáp Type-C/Lightning rồi mở StreamDesk để nhận luồng H.264 trực tiếp không cần nhập PIN; hoặc chọn PC từ danh sách quét LAN UDP `8588` rồi nhập mã PIN để truyền qua Wi-Fi (`SDVID02`).
- **Android (USB ADB hoặc Wi-Fi)**:
  1. Bật **Gỡ lỗi USB (USB Debugging)** trên Android và cài `StreamDesk-Android.apk`.
  2. Cắm cáp USB: `StreamDeskIOS.exe` tự giao tiếp ADB daemon (`127.0.0.1:5037`) để ánh xạ `adb reverse` cho cổng `8585` và `8587`; hoặc kết nối qua Wi-Fi cùng mạng LAN.
  3. Không cần cài APK vẫn có thể mở Chrome Android tới `http://127.0.0.1:8585` (qua `adb reverse`) để nhận luồng H.264 60 FPS qua WebCodecs `VideoDecoder`.

---

## Kiến trúc hệ thống

```mermaid
flowchart LR
  subgraph WIN["Windows 10/11 Host (StreamDeskIOS.exe)"]
    WGC["WGC Capture (GPU -7)"] --> BCAST["H264Broadcaster (D3D12VA / AMF / x264)"]
    GDI["Smart Delta JPEG 4:4:4"] --> AXUM["Axum Server (:8585 HTTP / WS / /ws-h264)"]
    TELE["Telemetry + WinRT GSMTC + WASAPI + Clipboard"] --> AXUM
    BCAST --> AXUM
    BCAST --> TCPVID["TCP Video Listener (:8587 SDVID01/02)"]
    UDP["UDP Discovery (:8588)"]
    USBMUX["Apple usbmuxd (:27015)"]
    ADB["ADB Daemon (:5037 reverse)"]
  end

  subgraph IOS["iPhone / iPad (iOS 12+)"]
    IOSAPP["StreamDesk IPA (AVSampleBuffer + WKWebView)"]
  end

  subgraph AND["Android (7.0 - 15)"]
    ANDAPP["StreamDesk APK (MediaCodec + WebView)"]
  end

  subgraph WEB["Trình duyệt (Safari / Chrome / Edge)"]
    BROWSER["Web UI (WebCodecs H.264 / Delta JPEG)"]
  end

  USBMUX -->|"USB Loopback 127.0.0.1:8586 & 8587"| IOSAPP
  TCPVID -->|"Wi-Fi LAN SDVID02 + PIN"| IOSAPP
  ADB -->|"adb reverse 8585 & 8587"| ANDAPP
  TCPVID -->|"Wi-Fi LAN SDVID02 + PIN"| ANDAPP
  AXUM -->|"HTTP / WS / WebCodecs"| BROWSER
  UDP -.->|"LAN Auto-Discovery"| IOSAPP
  UDP -.->|"LAN Auto-Discovery"| ANDAPP
```

### Bảng cổng mạng và giao thức

| Cổng | Giao thức | Phạm vi lắng nghe | Vai trò |
|---|---|---|---|
| `8585` | TCP (HTTP / WebSocket) | `0.0.0.0:8585` (Host) | Giao diện Web, API điều khiển, `/ws` (Delta JPEG + Telemetry + Input), `/ws-h264` (WebCodecs) |
| `8587` | TCP nhị phân (`SDVID01`/`SDVID02`) | `0.0.0.0:8587` (Host), `127.0.0.1:8587` (iOS USB) | Luồng H.264 AVCC gốc 60-120 FPS, cảm ứng/bàn phím và đồng bộ thông tin màn hình |
| `8588` | UDP | `0.0.0.0:8588` (Host) | Tự động dò tìm máy chủ Windows trong mạng LAN (`STREAMDESK_DISCOVER`) |
| `8586` | TCP ghép kênh (`SDUSB01`) | `127.0.0.1:8586` (iOS USB) | Cầu nối HTTP/WS nội bộ qua cáp Lightning/Type-C cho ứng dụng iOS |
| `27015` | TCP cục bộ (`usbmuxd`) | `127.0.0.1:27015` | Giao tiếp Apple Mobile Device Service để phát hiện và nối cáp iPhone/iPad |
| `5037` | TCP cục bộ (ADB daemon) | `127.0.0.1:5037` | Theo dõi thiết bị Android (`host:track-devices`) và tự ánh xạ `adb reverse` |

---

## Cơ chế bảo mật

| Bề mặt | Cơ chế bảo vệ đang áp dụng |
|---|---|
| **Xác thực PIN và chống dò mật khẩu** | So sánh thời gian hằng (`ct_eq`) trên mã PIN 6 chữ số; khóa IP 30 giây sau 5 lần sai trên cả `POST /api/auth`, `?pin=` và `SDVID02`. Chỉ tin cậy header `CF-Connecting-IP` và `X-Forwarded-For` khi kết nối TCP đến từ loopback (`cloudflared`/`ngrok`), ngăn giả mạo IP từ LAN; bảng theo dõi lỗi giới hạn cứng `2048` địa chỉ. |
| **Phiên đăng nhập và thu hồi tức thì** | Phiên lưu trong cookie `sd_session` (SHA-256 theo muối sinh ngẫu nhiên trong `config.json`) với cờ `HttpOnly`, `SameSite=Lax` và `Secure` qua HTTPS. Khi đổi mã PIN (`auth_revoked`), máy chủ hủy ngay task nhận lệnh của `/ws` và `/ws-h264` để chặn tiếp tục gửi thao tác. Ứng dụng iOS và Android xác thực Wi-Fi qua `POST /api/auth` nhận cookie thay vì gắn `?pin=` trên URL. |
| **Chống CSWSH, CSRF và Stored XSS** | Kiểm tra `Origin` khớp `Host` và chặn `Sec-Fetch-Site: cross-site` trên `/ws`, `/ws-h264` và các route `POST` thay đổi trạng thái (gồm `POST /api/config`). Endpoint `/api/media/thumbnail` dùng `Cache-Control: private`. Chuẩn hóa `btn.accent` và `btn.icon` theo allowlist ở cả backend (`config.rs`) lẫn frontend (`index.html`) để chặn Stored XSS. |
| **Giới hạn thực thi và tài nguyên** | Lệnh `open:` không phải URL HTTP/HTTPS chỉ chạy nếu thuộc danh sách công cụ an toàn hoặc đã cấu hình cục bộ trên máy chủ. TCP `:8587` giới hạn tối đa 16 kết nối đồng thời (`Semaphore`) kèm timeout 5 giây cho phần đọc payload. Bộ tải ảnh bìa HD chỉ cho phép hai tiền tố HTTPS (`youtube.com`, `i.ytimg.com`), trần dung lượng 2 MiB và TTL 60 giây cho cache âm. |
| **Cách ly trên thiết bị di động** | Hai cổng USB thụ động trên iOS (`:8586`, `:8587`) bind cố định `127.0.0.1` (`INADDR_LOOPBACK`) và xác minh địa chỉ loopback sau `accept()`, chặn truy cập từ mạng Wi-Fi LAN. `WKWebView` (iOS) và `WebView` (Android) khóa điều hướng và JS bridge chỉ trong phạm vi host mục tiêu. |

---

## Cấu trúc dự án

```text
stream-desk-ios/
├── Cargo.toml                         # Cấu hình crate Rust v6.2.1 (Thin LTO)
├── .github/
│   ├── dependabot.yml                 # Tự động kiểm tra bản vá cargo, gradle và github-actions
│   ├── PULL_REQUEST_TEMPLATE.md       # Checklist kiểm tra trước khi review Pull Request
│   ├── ISSUE_TEMPLATE/                # Biểu mẫu báo lỗi và đề xuất tính năng
│   └── workflows/
│       ├── ci-windows-rust.yml        # CI Windows: verify_ios12_web.py, test, clippy, release
│       ├── build-ios-ipa.yml          # CI macOS: biên dịch StreamDesk-iOS12.ipa (PR & Release)
│       └── build-android-apk.yml      # CI Ubuntu: biên dịch StreamDesk-Android.apk (PR & Release)
├── docs/
│   └── screenshots/                   # 9 ảnh chụp giao diện thực tế Windows PC Studio & iPad/Web
├── scripts/
│   ├── download-deps.ps1              # Tải cloudflared.exe và VDD-Control
│   └── verify_ios12_web.py            # Kiểm định cú pháp ES5/CSS tương thích iOS 12.5.8 WebKit
├── src/
│   ├── main.rs                        # Điểm khởi chạy GUI, --self-test và --screenshot-tabs
│   ├── config.rs                      # Lưu nguyên tử config.json, SHA-256 session, chuẩn hóa deck
│   ├── server.rs                      # Máy chủ Axum HTTP/WS/WebCodecs, xác thực & kiểm tra Origin
│   ├── telemetry.rs                   # Đọc CPU/RAM/GPU/Pin 30 mẫu, GSMTC & nâng cấp ảnh bìa HD
│   ├── audio.rs                       # Bộ trộn âm thanh WASAPI theo ứng dụng và tắt micro
│   ├── clipboard.rs                   # Đồng bộ clipboard 2 chiều UTF-16 với RAII guard
│   ├── usb_mux.rs                     # Giao thức Apple usbmuxd (127.0.0.1:27015)
│   ├── usb_video.rs                   # H264Broadcaster, TCP :8587 (SDVID01/02) & UDP :8588
│   ├── wgc_capture.rs                 # Chụp màn hình Windows.Graphics.Capture ưu tiên GPU thấp
│   ├── adb_bridge.rs                  # Giao thức ADB daemon (127.0.0.1:5037) tự chạy adb reverse
│   ├── tray.rs                        # Biểu tượng khay hệ thống Windows Win32
│   ├── ui_theme.rs                    # Hệ thống giao diện BankDash & bộ dựng mesh bo góc mượt
│   ├── gui/                           # Ứng dụng PC Studio tách theo tab (mod, connect, themes, buttons, system)
│   ├── win_capture/                   # GDI capture, nhập liệu FIFO, quản lý cửa sổ & VDD (RAII handles)
│   └── web/
│       ├── index.html                 # Ứng dụng Web/iPad (ES5/CSS an toàn cho iOS 12.5.8+)
│       └── icon.png                   # Biểu tượng ứng dụng 180x180
├── ios-app/                           # Ứng dụng Objective-C iOS 12.0+ (AVSampleBufferDisplayLayer/Renderer)
└── android-app/                       # Ứng dụng Kotlin Android 7-15 (MediaCodec SurfaceView + WebView)
```

---

## Biên dịch và kiểm thử

Yêu cầu môi trường phát triển trên Windows: **Rust stable toolchain** (kèm `clippy`), **Python 3** và **Node.js** (phục vụ `node --check` trong bộ kiểm định WebKit).

1. Kiểm định tương thích WebKit iOS 12.5.8 (ES5 và CSS):
   ```powershell
   python .\scripts\verify_ios12_web.py --self-test
   ```
2. Chạy toàn bộ 27 unit test Rust và kiểm tra lint tĩnh nghiêm ngặt:
   ```powershell
   cargo test --all-targets
   cargo clippy --all-targets -- -D warnings
   ```
3. Biên dịch bản phát hành Windows và chạy 12 bước tự kiểm tra hệ thống:
   ```powershell
   cargo build --release
   Start-Process -FilePath .\target\release\StreamDeskIOS.exe -ArgumentList "--self-test" -Wait -PassThru
   ```
4. Chụp lại bộ 6 ảnh màn hình Windows PC Studio vào thư mục tạm (phục vụ kiểm tra giao diện):
   ```powershell
   Start-Process -FilePath .\target\release\StreamDeskIOS.exe -ArgumentList @("--screenshot-tabs", ".\tmp-shots") -Wait -PassThru
   ```

---

## Khắc phục sự cố

<details>
<summary><strong>iPad / iPhone cắm cáp USB nhưng không hiện kết nối</strong></summary>

1. Kiểm tra Windows đã cài **iTunes** (bản cài trực tiếp hoặc Microsoft Store) hoặc ứng dụng **Apple Devices** và dịch vụ `Apple Mobile Device Service` đang ở trạng thái **Running**.
2. Rút cáp cắm lại, bấm **Tin cậy máy tính này (Trust)** trên iPad/iPhone rồi mở ứng dụng StreamDesk trên thiết bị.
3. Xác nhận trạng thái mục **Apple Mobile Device** trong tab **Tổng quan** chuyển sang màu xanh.

</details>

<details>
<summary><strong>Android cắm cáp USB không tự mở kết nối ADB</strong></summary>

1. Bật **Tùy chọn nhà phát triển (Developer Options)** và bật **Gỡ lỗi USB (USB Debugging)** trên điện thoại/máy tính bảng Android.
2. Chấp nhận hộp thoại **Allow USB debugging** trên màn hình Android khi cắm vào Windows.
3. Đảm bảo `adb.exe` có trong `PATH` hoặc đặt tại `bin\platform-tools\adb.exe` để `StreamDeskIOS.exe` tự ánh xạ cổng `8585` và `8587`.

</details>

<details>
<summary><strong>Không kết nối được qua Wi-Fi cùng mạng LAN</strong></summary>

1. Mở tab **Tổng quan** trên Windows PC Studio và bấm **Mở Tường lửa** để cấp quyền cho TCP `8585`, TCP `8587` và UDP `8588`.
2. Kiểm tra Windows và thiết bị phụ đang kết nối cùng mạng Wi-Fi (và router không bật chế độ cách ly thiết bị AP Isolation).
3. Kiểm tra lại mã PIN 6 chữ số hiển thị trên thẻ **Kết nối chính**; nếu nhập sai 5 lần liên tiếp, máy chủ tạm khóa IP trong 30 giây.

</details>

<details>
<summary><strong>Màn hình ảo thứ 3 (VDD) báo dừng hoặc lỗi Code 43</strong></summary>

1. Mở tab **Hệ thống** trên Windows PC Studio và bấm **Khởi động lại Màn 3 ảo (Tự sửa Code 43)**.
2. Nếu dùng laptop có cả iGPU và GPU rời, bấm **Gắn cố định iGPU** để giữ ổn định tần số quét màn hình chính khi chụp màn hình phụ.

</details>

---

## Đóng góp

Dự án áp dụng quy trình **GitHub Flow**:

1. Tạo Issue bằng mẫu có sẵn trong [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/) để mô tả lỗi hoặc đề xuất cải tiến.
2. Tách nhánh mới từ `main` (`fix/...`, `feat/...`, `docs/...`), không push trực tiếp lên `main`.
3. Chạy đầy đủ bộ kiểm thử cục bộ ở mục [Biên dịch và kiểm thử](#biên-dịch-và-kiểm-thử) và hoàn thành checklist trong [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).
4. Mở Pull Request về `main`, chờ toàn bộ GitHub Actions CI báo xanh và hoàn tất Code Review trước khi merge.
