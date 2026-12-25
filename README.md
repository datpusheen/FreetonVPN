<div align="center">

<img src="website/assets/images/logo.png" alt="Freeton VPN" width="84" height="84" />

# Freeton VPN

**Ứng dụng VPN miễn phí, mã nguồn mở và gọn nhẹ cho Windows 10/11 (64-bit)**<br />
Kết nối nhanh tới máy chủ **Proton VPN Free** hoặc **Cloudflare WARP / WARP+** với giao diện trực quan, tự động tìm đường truyền tốt nhất.

Windows 10/11 (64-bit) · Phiên bản mới nhất: **v3.4.0** · Có tiện ích cho Chrome / Edge / Firefox

**[Tải bộ cài Windows (v3.4.0)](https://github.com/datpusheen/FreetonVPN/releases)** · [Thông tin bản phát hành & SHA-256](version-rust.json) · [Tiện ích trình duyệt](browser-extension/README.md)

</div>

## Freeton VPN làm được gì?

- **🌐 Lướt web riêng tư, linh hoạt nguồn kết nối:**
  - Tự động quét và chấm điểm các máy chủ **Proton VPN Free** theo độ trễ và mức tải (hiển thị màu xanh / vàng / đỏ) để chọn nơi ổn định nhất cho bạn.
  - Tích hợp sẵn **Cloudflare WARP / WARP+**: kích hoạt dùng ngay chỉ với 1 lần bấm hoặc nhập tệp `.conf` — **không bắt buộc phải có tài khoản Proton**.
- **🎮 Chơi game ổn định hơn với Game Mode:**
  - Đo độ trễ thực tế tới máy chủ game (**VALORANT**, **Minecraft**, **Roblox**) và so sánh trực tiếp với mạng hiện tại để gợi ý tuyến đường mượt nhất — hoặc báo rõ nếu mạng thường đã tốt hơn.
- **✨ Gọn nhẹ và tiện cho dùng hằng ngày:**
  - Giao diện hiện đại với **địa cầu 3D tương tác** và 4 bảng màu tùy chỉnh (*Xanh ngọc*, *Tím*, *OLED*, *Windows*).
  - **Chỉ hỏi quyền Admin (UAC) 1 lần khi cài đặt:** sau đó bạn bật/tắt VPN hay chuyển máy chủ ngay từ khay hệ thống (System Tray) mà không bị Windows hỏi lại.
  - **Không làm rớt mạng nội bộ (LAN):** có nút giữ kết nối tới máy in, NAS, thiết bị trong cùng Wi-Fi/LAN và hỗ trợ thêm dải IP ngoại lệ.
  - **An toàn, không cài thêm phần mềm phụ:** không cần cài riêng công cụ ngoài, phiên đăng nhập được mã hóa trong trình quản lý bảo mật sẵn có của Windows và hỗ trợ tự cập nhật có kiểm tra tính toàn vẹn tệp.

## Bắt đầu trong 3 bước

1. **Tải và cài đặt (chỉ làm 1 lần)**
   - Tải tệp **`FreetonVPN-Setup-x64.exe`** tại trang [GitHub Releases](https://github.com/datpusheen/FreetonVPN/releases) (có tệp `.sha256` đi kèm nếu bạn muốn đối chiếu).
   - Chạy bộ cài để ứng dụng tự thiết lập vào `C:\Program Files\FreetonVPN\`, cấu hình dịch vụ nền và tạo lối tắt trong Start Menu.
   - > **Lưu ý về cảnh báo Windows SmartScreen:** Vì tệp cài đặt của dự án cá nhân chưa có chữ ký số thương mại, lần đầu mở Windows có thể hiện bảng xanh *"Windows protected your PC"*. Bạn có thể kiểm tra trước mã SHA-256 với [`version-rust.json`](version-rust.json), sau đó bấm **More info → Run anyway** để cài đặt bình thường.

2. **Chọn nguồn VPN của bạn**
   - Mở **Freeton VPN** từ Start Menu hoặc khay hệ thống (System Tray):
     - **Dùng tài khoản Proton (miễn phí):** Đăng nhập bằng email và mật khẩu Proton ngay trong app (hỗ trợ mã 2FA và cửa sổ xác minh CAPTCHA tích hợp sẵn nếu Proton yêu cầu).
     - **Dùng nhanh Cloudflare WARP (không cần nick Proton):** Bấm biểu tượng **Tài khoản & Nguồn VPN** (hình người trên thanh trên cùng) → chọn **Kích hoạt tự động** hoặc **Nhập .conf**.

3. **Chọn máy chủ và kết nối**
   - Chọn quốc gia trực tiếp trên địa cầu 3D, mở danh sách máy chủ hoặc để chế độ **Tự động chọn tốt nhất**, rồi gạt công tắc để bật VPN.
   - Muốn tối ưu đường truyền khi chơi game, bấm biểu tượng **tay cầm Game Mode** trên thanh công cụ.
   - Trong **Cài Đặt Hệ Thống**, bạn có thể đổi bảng màu, bật khởi động cùng Windows, bật cho phép mạng LAN nội bộ, tùy chỉnh DNS/Port, nhập tệp `.conf` hoặc bấm **Sửa dịch vụ** nếu dịch vụ nền bị dừng.

**Gỡ cài đặt sạch sẽ:** Mở `Uninstall Freeton VPN` trong Start Menu hoặc gỡ qua *Windows Settings → Apps* — bộ gỡ sẽ tự ngắt kết nối và dọn sạch dịch vụ nền.

## Chỉ muốn dùng trên trình duyệt?

Nếu bạn chỉ cần đổi vùng khi duyệt web (hoặc đang dùng máy không chạy Windows), dự án có sẵn **Freeton Browser VPN Extension** cho **Chrome / Edge (Chromium)** và **Firefox / Zen**.

- Tiện ích đăng nhập Proton trực tiếp trong tab riêng, liệt kê máy chủ miễn phí kèm mức tải hiện tại và chuyển đổi nhanh ngay trên thanh công cụ trình duyệt.
- **Lưu ý khác biệt:** Tiện ích chỉ bảo vệ lưu lượng duyệt web bên trong trình duyệt đó — không bảo vệ các ứng dụng/game khác trên máy và không có đo ping hay Game Mode như bản Windows.

👉 Xem hướng dẫn cài đặt chi tiết và đóng gói tại [`browser-extension/README.md`](browser-extension/README.md).

## Câu hỏi thường gặp (FAQ)

- **Freeton VPN có miễn phí không?**
  Có. Phần mềm hoàn toàn miễn phí và mã nguồn mở; bạn sử dụng kèm tài khoản Proton VPN Free hoặc Cloudflare WARP miễn phí.
- **Không có tài khoản Proton có dùng được không?**
  Được. Bạn chỉ cần mở mục **Tài khoản & Nguồn VPN** ở góc trên và bấm kích hoạt **Cloudflare WARP** là kết nối được ngay.
- **Tại sao Windows hiện cảnh báo SmartScreen khi mở file cài đặt?**
  Do trình cài đặt chưa gắn chứng chỉ số thương mại. Bạn có thể kiểm tra mã SHA-256 trong [`version-rust.json`](version-rust.json) (hoặc tự build từ mã nguồn bên dưới) để yên tâm trước khi cài.
- **Bật VPN xong không truy cập được máy in hoặc thư mục chia sẻ LAN?**
  Vào **Cài Đặt Hệ Thống** → bật **Cho phép truy cập mạng LAN nội bộ** (hoặc nhập thêm dải IP ngoại lệ) → bấm **Lưu & Áp dụng**.
- **Ứng dụng có lưu mật khẩu hay thu thập dữ liệu không?**
  Không. Mật khẩu không bị ghi ra đĩa, thông tin phiên/khóa được lưu mã hóa trong **Windows Credential Manager** trên chính máy bạn và app không gửi dữ liệu theo dõi.

---

## Dành cho lập trình viên (Kỹ thuật & Kiến trúc)

### Kiến trúc tổng quan (v3.4.0)

Từ **v3.4.0**, ứng dụng desktop sử dụng giao diện **Flutter Desktop (Material 3)** giao tiếp với lõi hệ thống viết bằng **Rust** và **WireGuardNT** nhúng sẵn:

```text
FreetonVPN.exe (Flutter Desktop Material 3 + Địa cầu 3D)
      │  stdin / stdout (NDJSON)
      ▼
freeton-bridge.exe (Rust: Proton SRP/OpenPGP, API, ICMP Win32, WARP, Game Mode, WebView2 CAPTCHA, Tray, Credential Manager)
      │  Windows Named Pipe (\\.\pipe\FreetonVPNService)
      ▼
FreetonVPNService.exe (Windows Service phân quyền riêng — không hỏi UAC hằng ngày)
      │  Điều khiển WireGuardTunnel$FreetonVPN
      ▼
WireGuardNT (tunnel.dll + wireguard.dll)
```

- **Xác thực & cập nhật:** Hỗ trợ đăng nhập Proton SRP thuần Rust kèm kiểm tra chữ ký OpenPGP modulus, 2FA và WebView2 CAPTCHA (không đọc cookie trình duyệt). Auto-updater kiểm tra [`version-rust.json`](version-rust.json) và xác thực SHA-256 trước khi chạy trình cài đặt nâng cấp im lặng (`/S`).
- **Đo đạc & xác minh tunnel:** Quét ping ICMP đa luồng bằng `Win32 IcmpSendEcho`; chỉ xác nhận trạng thái **Đã kết nối** sau khi xác minh WireGuard handshake qua `wireguard.dll` và DNS phản hồi qua tunnel.

<details>
<summary>Cấu trúc dự án</summary>

| Thư mục / Tệp | Vai trò |
| --- | --- |
| `flutter/` | Giao diện desktop Material 3 (`FreetonVPN.exe`), địa cầu 3D tương tác, Game Mode UI và bridge client (`flutter/scripts/build_windows_prototype.ps1` để build nhanh bản thử nghiệm) |
| `rust/freeton-core/` | Lõi Rust: Proton SRP/OpenPGP, API client, ICMP pinger Win32, Cloudflare WARP, Game Mode benchmark, Windows Credential Manager, auto-updater SHA-256, WireGuard helpers |
| `rust/freeton-bridge/` | Tiến trình cầu nối NDJSON (`freeton-bridge.exe`), tray icon, WebView2 CAPTCHA và giao tiếp Named Pipe tới service |
| `rust/freeton-service/` | Dịch vụ nền `FreetonVPNService.exe` và runner `WireGuardTunnel$FreetonVPN` (`tunnel.dll` + `wireguard.dll`) |
| `rust/freeton-app/` | Giao diện `egui`/`eframe` cũ (legacy, giữ lại trong Cargo workspace để tham khảo; không còn đóng gói vào bộ cài v3.4.0) |
| `rust/scripts/build_windows.ps1` | Script tổng hợp: stage WireGuard DLL, chạy test, build Flutter + Rust, đóng gói NSIS và cập nhật manifest |
| `rust/installer/freeton.nsi` | Script cài đặt và gỡ cài đặt NSIS x64 |
| `version-rust.json` | Manifest phát hành cho kênh desktop v3.x (hiện tại `3.4.0`) |
| `version.json` | Manifest legacy v2.4.3 (giữ lại cho người dùng v2.x cũ) |
| `browser-extension/` | Mã nguồn chung và script đóng gói extension Manifest V3 cho Chromium và Firefox |
| `website/` | Trang web tĩnh giới thiệu dự án (tự deploy qua [`.github/workflows/static.yml`](.github/workflows/static.yml)) |
| `docs/`, `archive/` | Tài liệu thiết kế/kế hoạch kỹ thuật và bản lưu trữ tham khảo cũ |
| `dist/` | Thư mục chứa bộ cài, extension và checksum sau khi build (git-ignored) |

</details>

<details>
<summary>Tự build & đóng gói từ mã nguồn</summary>

#### 1. Desktop Windows (x64)

Yêu cầu trên Windows 10/11 x64:

- **Flutter SDK** (`flutter.bat` có trên `PATH` hoặc đặt tại `E:\flutter\bin\flutter.bat`)
- **Rust toolchain** (`rustup`, target `stable-x86_64-pc-windows-msvc`) + **Visual Studio Build Tools** (*Desktop development with C++* & Windows 10/11 SDK)
- **Go** (`C:\Program Files\Go\bin`) và `git`
- **NSIS 3** (`C:\Program Files (x86)\NSIS\makensis.exe`)

Chạy pipeline kiểm thử, build và đóng gói toàn bộ từ thư mục gốc repo:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\rust\scripts\build_windows.ps1
```

Các bước mà [`rust/scripts/build_windows.ps1`](rust/scripts/build_windows.ps1) thực hiện:

1. Clone và xác minh commit tag `v1.1.1` của `wireguard-windows` vào `rust/build/wireguard-windows/`, chạy `embeddable-dll-service\build.bat` và stage `tunnel.dll` vào `rust/assets/bin/tunnel.dll`.
2. Tải và kiểm tra SHA-256 gói `wireguard-nt-1.1.zip`, giải nén `amd64/wireguard.dll` vào `rust/assets/bin/wireguard.dll`.
3. Chạy kiểm thử (`cargo test --manifest-path rust/Cargo.toml --workspace`, `flutter analyze --no-fatal-infos`, `flutter test`), sau đó build release `freeton-service`, `freeton-bridge` và `flutter build windows --release`.
4. Biên dịch [`rust/installer/freeton.nsi`](rust/installer/freeton.nsi) bằng `makensis.exe` để xuất ra `dist/FreetonVPN-Setup-x64.exe`, `dist/FreetonVPN-Setup-x64.exe.sha256` và cập nhật [`version-rust.json`](version-rust.json) với `file_size_bytes` và `sha256` chính xác.

#### 2. Browser Extension (Chromium & Firefox)

```powershell
npm ci --prefix .\browser-extension
.\browser-extension\build.ps1
```

Thư mục giải nén và file ZIP được xuất ra `dist/browser-extension/` (`chromium/`, `Freeton-Browser-VPN-chromium.zip`, `firefox/`, `Freeton-Browser-VPN-firefox.zip`). Xem hướng dẫn nạp cục bộ tại [`browser-extension/README.md`](browser-extension/README.md).

</details>

## Bản Android & Danh mục game động (`games-catalog.json`)

Mã nguồn bản **Android (Android 10+ / API 29+, không cần root)** dùng chung lõi Rust (`freeton-core` + `freeton-engine`) và giao diện Flutter Material 3 với bản Windows:

- **Điều hướng 4 tab tối ưu một tay:** *Kết nối* · *Máy chủ* · *Game Mode* · *Cài đặt* (ẩn ở màn hình đăng nhập; tự tạm dừng vẽ địa cầu 3D khi đổi tab hoặc xuống nền).
- **Xác minh kết nối trung thực:** sử dụng `com.wireguard.android:tunnel` (`GoBackend`), chỉ hiển thị **Đã kết nối** sau khi xác minh cả bắt tay WireGuard mới lẫn phản hồi DNS qua đường hầm; bí mật lưu trong Android Keystore (`AES-256-GCM`).
- **Danh mục game JSON gắn nhãn nền tảng dùng chung:** cả PC và Android đọc chung [`games-catalog.json`](games-catalog.json) (nhãn `pc`, `mobile`, hoặc cả hai). Thêm game mới vào tệp JSON này sẽ tự động đồng bộ xuống đúng nền tảng mà **không cần cập nhật ứng dụng**.
- **Đóng gói tách biệt:** Android dùng [`version-android.json`](version-android.json), build qua [`rust/scripts/build_android.ps1`](rust/scripts/build_android.ps1) hoặc GitHub Actions workflow [`.github/workflows/android-build.yml`](.github/workflows/android-build.yml) (xuất APK kèm `.sha256`).

## Giấy phép

Freeton VPN được phát hành theo giấy phép **GNU General Public License v3.0 hoặc mới hơn (`GPL-3.0-or-later`)** — xem toàn văn tại [`LICENSE`](LICENSE).

Các thư viện và thành phần bên thứ ba đi kèm giữ nguyên giấy phép gốc của chúng (ví dụ: `wireguard-windows` theo MIT, `com.wireguard.android:tunnel` theo Apache-2.0, `openpgp` theo LGPL-3.0+, và tệp nhị phân dựng sẵn `wireguard.dll` theo WireGuardNT Prebuilt Binaries License).

## Tuyên bố pháp lý

Freeton VPN là dự án mã nguồn mở độc lập, không thuộc sở hữu, không liên kết và không được ủy quyền hay tài trợ bởi Proton AG, Proton VPN hoặc Cloudflare. Phần mềm được cung cấp nguyên trạng (*as-is*).
