<div align="center">

<img src="website/assets/images/logo.png" alt="Freeton VPN" width="84" height="84" />

# Freeton VPN

**Ứng dụng VPN miễn phí, mã nguồn mở và gọn nhẹ cho Windows 10/11 (64-bit) & Android 10+**<br />
Kết nối nhanh tới **Cloudflare WARP / WARP+** (1 chạm, không cần tài khoản) hoặc **Proton VPN Free** với giao diện Material 3 trực quan, Địa cầu 3D và tự động tìm đường truyền tốt nhất.

Windows 10/11 (64-bit) · Android 10+ (API 29+, không cần root) · Phiên bản mới nhất: **v3.4.1** · Có tiện ích cho Chromium / Firefox

**[Tải Freeton VPN v3.4.1 (Windows & Android)](https://github.com/datpusheen/FreetonVPN/releases/tag/v3.4.1)** · [SHA-256 Windows](version-rust.json) · [SHA-256 Android](version-android.json) · [Tiện ích trình duyệt](browser-extension/README.md)

</div>

## Freeton VPN làm được gì?

- **🌐 Lướt web riêng tư, linh hoạt nguồn kết nối:**
  - Tích hợp sẵn **Cloudflare WARP / WARP+**: kích hoạt dùng ngay chỉ với 1 lần bấm hoặc nhập tệp `.conf` — **không bắt buộc phải có tài khoản Proton**.
  - Tự động quét và chấm điểm các máy chủ **Proton VPN Free** theo độ trễ và mức tải (hiển thị màu xanh / vàng / đỏ) để chọn nơi ổn định nhất cho bạn (hỗ trợ đăng nhập 2FA và CAPTCHA tích hợp sẵn).
- **🎮 Chơi game ổn định hơn với Game Mode (PC & Mobile):**
  - Đo độ trễ thực tế tới máy chủ game (**VALORANT** trên PC, **Minecraft** và **Roblox** trên cả PC & Mobile) và so sánh trực tiếp với mạng hiện tại để gợi ý tuyến đường mượt nhất — hoặc báo rõ nếu mạng thường đã tốt hơn.
  - Từ **v3.4.1**, cả Windows và Android dùng chung danh mục động [`games-catalog.json`](games-catalog.json) gắn nhãn nền tảng (`pc` / `mobile`), giúp cập nhật thêm game mới mà không cần cài lại ứng dụng.
- **✨ Gọn nhẹ, đồng nhất và tiện cho dùng hằng ngày:**
  - Giao diện **Flutter Material 3** hiện đại với **địa cầu 3D tương tác** (tự tạm dừng vẽ khi đổi tab, thu nhỏ hoặc chạy nền) và **4 bảng màu dạng ô tròn** (*Xanh ngọc*, *Tím*, *OLED*, *Windows*). Màn hình **Cài đặt Hệ thống** thu gọn mặc định các mục nâng cao (*WireGuard & Mạng*, *Dịch vụ nền*) cho gọn gàng.
  - **Trên Windows 10/11 x64:** chỉ hỏi quyền Admin (UAC) 1 lần khi cài đặt; hỗ trợ **Khởi động cùng Windows** kèm tùy chọn **Khởi động thu nhỏ (Start minimized)** ẩn thẳng xuống khay hệ thống và khôi phục 1 chạm; có nút giữ mạng nội bộ (LAN) cho máy in, NAS và thêm dải IP ngoại lệ.
  - **Trên Android 10+ (không cần root):** thanh điều hướng 4 tab tối ưu một tay (*Kết nối* · *Máy chủ* · *Game Mode* · *Cài đặt*), xác minh thực tế bắt tay WireGuard và phản hồi DNS qua đường hầm trước khi báo **Đã kết nối**.
  - **An toàn & tự cập nhật:** không cần cài thêm phần mềm phụ, mật khẩu không bị ghi ra đĩa, thông tin phiên được mã hóa trong trình quản lý bảo mật hệ thống (**Windows Credential Manager** / **Android Keystore `AES-256-GCM`**) và tự cập nhật có kiểm tra mã **SHA-256**.

## Bắt đầu trong 3 bước

1. **Tải và cài đặt**
   - Truy cập trang [GitHub Releases (v3.4.1)](https://github.com/datpusheen/FreetonVPN/releases/tag/v3.4.1) và tải đúng gói cho thiết bị của bạn (có tệp `.sha256` đi kèm để đối chiếu):
     - **Windows 10/11 (64-bit):** Tải **`FreetonVPN-Setup-x64.exe`** và chạy bộ cài (chỉ hỏi UAC 1 lần). Ứng dụng tự thiết lập vào `C:\Program Files\FreetonVPN\`, cấu hình dịch vụ nền và tạo lối tắt trong Start Menu.
     - **Android 10+ (API 29+, `arm64-v8a` / `armeabi-v7a`):** Tải **`FreetonVPN-android-release.apk`** và cài đặt trực tiếp (không cần root). Nếu đang dùng bản cũ hơn, bạn có thể cài đè trực tiếp hoặc cập nhật ngay trong app mà vẫn giữ nguyên tài khoản và cấu hình.
   - > **Lưu ý về cảnh báo SmartScreen / Play Protect:** Vì bộ cài Windows chưa có chữ ký số thương mại (Authenticode) và APK Android phân phối ngoài Google Play Store, hệ thống có thể hiện cảnh báo lần đầu. Bạn có thể đối chiếu trước mã SHA-256 với [`version-rust.json`](version-rust.json) (Windows) hoặc [`version-android.json`](version-android.json) (Android), rồi chọn **More info → Run anyway** (Windows) hoặc cho phép cài đặt (Android).

2. **Chọn nguồn VPN của bạn**
   - Mở **Freeton VPN**:
     - **Dùng nhanh Cloudflare WARP (không cần nick Proton):** Chọn kích hoạt **Cloudflare WARP** 1 chạm hoặc nhập tệp `.conf` (trên Windows bấm biểu tượng **Tài khoản & Nguồn VPN** trên thanh trên cùng; trên Android chọn ngay ở màn hình đăng nhập hoặc tab **Cài đặt**).
     - **Dùng tài khoản Proton (miễn phí):** Đăng nhập bằng email và mật khẩu Proton ngay trong app (hỗ trợ mã 2FA và cửa sổ xác minh CAPTCHA tích hợp sẵn nếu Proton yêu cầu).

3. **Chọn máy chủ và kết nối**
   - Chọn quốc gia trực tiếp trên địa cầu 3D, mở danh sách máy chủ hoặc để chế độ **Tự động chọn tốt nhất**, rồi gạt công tắc để bật VPN.
   - Muốn tối ưu đường truyền khi chơi game, mở **Game Mode** (biểu tượng tay cầm trên thanh công cụ Windows hoặc tab **Game Mode** trên Android).
   - Trong **Cài Đặt Hệ Thống**, bạn có thể đổi bảng màu Material 3, bật cho phép mạng LAN nội bộ, tùy chỉnh DNS/Port, nhập tệp `.conf`, kiểm tra bản cập nhật mới — và trên Windows có thêm **Khởi động cùng Windows**, **Khởi động thu nhỏ (Start minimized)** cũng như nút **Sửa dịch vụ** nếu dịch vụ nền bị dừng.

**Gỡ cài đặt sạch sẽ (Windows):** Mở `Uninstall Freeton VPN` trong Start Menu hoặc gỡ qua *Windows Settings → Apps* — bộ gỡ sẽ tự ngắt kết nối và dọn sạch dịch vụ nền.

## Chỉ muốn dùng trên trình duyệt?

Nếu bạn chỉ cần đổi vùng khi duyệt web (hoặc đang dùng máy không chạy Windows), dự án có sẵn **Freeton Browser VPN Extension** cho **trình duyệt nhân Chromium** và **Firefox / Zen**.

- Tiện ích đăng nhập Proton trực tiếp trong tab riêng, liệt kê máy chủ miễn phí kèm mức tải hiện tại và chuyển đổi nhanh ngay trên thanh công cụ trình duyệt.
- **Lưu ý khác biệt:** Tiện ích chỉ bảo vệ lưu lượng duyệt web bên trong trình duyệt đó — không bảo vệ các ứng dụng/game khác trên máy và không có đo ping hay Game Mode như ứng dụng Windows / Android.

👉 Xem hướng dẫn cài đặt chi tiết và đóng gói tại [`browser-extension/README.md`](browser-extension/README.md).

## Câu hỏi thường gặp (FAQ)

- **Freeton VPN có miễn phí không?**
  Có. Phần mềm hoàn toàn miễn phí và mã nguồn mở theo giấy phép `GPL-3.0-or-later`; bạn sử dụng kèm Cloudflare WARP miễn phí hoặc tài khoản Proton VPN Free.
- **Không có tài khoản Proton có dùng được không?**
  Được. Bạn chỉ cần kích hoạt **Cloudflare WARP** ngay trong ứng dụng là kết nối được lập tức mà không cần đăng nhập.
- **Tại sao Windows hiện cảnh báo SmartScreen (hoặc Android báo Play Protect)?**
  Do bộ cài Windows chưa gắn chứng chỉ số thương mại và APK Android được phát hành trực tiếp trên GitHub Releases ngoài Google Play Store. Bạn có thể kiểm tra mã SHA-256 trong [`version-rust.json`](version-rust.json) / [`version-android.json`](version-android.json) (hoặc tự build từ mã nguồn bên dưới) để yên tâm trước khi cài.
- **Bật VPN xong không truy cập được máy in hoặc thư mục chia sẻ LAN?**
  Vào **Cài Đặt Hệ Thống** → mở mục **Cài đặt WireGuard & Mạng** → bật **Cho phép truy cập mạng LAN nội bộ** (hoặc nhập thêm dải IP ngoại lệ) → bấm **Lưu & Áp dụng**.
- **Ứng dụng có lưu mật khẩu hay thu thập dữ liệu không?**
  Không. Mật khẩu không bị ghi ra đĩa, thông tin phiên/khóa được lưu mã hóa trong **Windows Credential Manager** (Windows) hoặc **Android Keystore (`AES-256-GCM`)** (Android) ngay trên thiết bị của bạn và app không gửi dữ liệu theo dõi.

---

## Dành cho lập trình viên (Kỹ thuật & Kiến trúc)

### Kiến trúc tổng quan (v3.4.1)

Từ **v3.4.x** (hiện tại **v3.4.1**), cả bản **Windows Desktop** và **Android** dùng chung giao diện **Flutter (Material 3)** cùng lõi xử lý viết bằng **Rust** (`freeton-core` + `freeton-engine`) và danh mục game động [`games-catalog.json`](games-catalog.json):

```text
Windows 10/11 x64:
FreetonVPN.exe (Flutter Desktop Material 3 + Địa cầu 3D)
      │  stdin / stdout (NDJSON)
      ▼
freeton-bridge.exe (Rust: freeton-engine + freeton-core, Tray, WebView2 CAPTCHA, Credential Manager)
      │  Windows Named Pipe (\\.\pipe\FreetonVPNService)
      ▼
FreetonVPNService.exe (Windows Service phân quyền riêng — không hỏi UAC hằng ngày)
      │  Điều khiển WireGuardTunnel$FreetonVPN
      ▼
WireGuardNT (tunnel.dll + wireguard.dll)

Android 10+ (API 29+):
Freeton VPN APK (Flutter Material 3 — 4 tab + Địa cầu 3D)
      │  MethodChannel & EventChannel
      ▼
FreetonBridgePlugin.kt (Kotlin: Android Keystore AES-256-GCM, CaptchaWebViewActivity, APK updater)
      │  JNI
      ▼
libfreeton_android.so (Rust: freeton-android + freeton-engine + freeton-core)
      │  FreetonVpnService (Android VpnService)
      ▼
com.wireguard.android:tunnel (GoBackend)
```

- **Xác thực & cập nhật:** Hỗ trợ đăng nhập Proton SRP thuần Rust kèm kiểm tra chữ ký OpenPGP modulus, 2FA và CAPTCHA trong ứng dụng (WebView2 trên Windows, WebView trên Android — không đọc cookie trình duyệt). Auto-updater xác thực SHA-256 qua [`version-rust.json`](version-rust.json) (Windows, cài nâng cấp im lặng `/S`) và [`version-android.json`](version-android.json) (Android, tải APK và mở trình cài đặt hệ thống).
- **Đo đạc & xác minh tunnel:** Chỉ xác nhận trạng thái **Đã kết nối** sau khi xác minh bắt tay WireGuard mới lẫn phản hồi DNS qua đường hầm (qua `wireguard.dll` trên Windows và `GoBackend` trên Android). Trên Windows, quét ping ICMP đa luồng bằng `Win32 IcmpSendEcho`.
- **Danh mục Game Mode dùng chung:** Cả PC và Android đều tải và lọc [`games-catalog.json`](games-catalog.json) theo nhãn nền tảng (`pc`, `mobile`), không dùng danh mục tĩnh hard-code.

<details>
<summary>Cấu trúc dự án</summary>

| Thư mục / Tệp | Vai trò |
| --- | --- |
| `flutter/` | Giao diện **Flutter Material 3** dùng chung cho Windows (`FreetonVPN.exe`) và Android (APK, Kotlin plugin trong `flutter/android/`), địa cầu 3D tương tác, Game Mode UI và bridge client (`flutter/scripts/build_windows_prototype.ps1` để build nhanh bản thử nghiệm Windows) |
| `rust/freeton-core/` | Lõi Rust dùng chung: Proton SRP/OpenPGP, API client, ICMP pinger Win32, Cloudflare WARP, Game Mode benchmark & parser `games-catalog.json`, Windows Credential Manager, auto-updater SHA-256 (Windows & Android), WireGuard helpers |
| `rust/freeton-engine/` | Engine xử lý lệnh và trạng thái đa nền tảng (host trait trừu tượng cho Windows bridge và Android JNI) |
| `rust/freeton-bridge/` | Tiến trình cầu nối NDJSON trên Windows (`freeton-bridge.exe`), tray icon, WebView2 CAPTCHA và giao tiếp Named Pipe tới service |
| `rust/freeton-service/` | Dịch vụ nền Windows `FreetonVPNService.exe` và runner `WireGuardTunnel$FreetonVPN` (`tunnel.dll` + `wireguard.dll`) |
| `rust/freeton-android/` | Thư viện native JNI (`libfreeton_android.so`) nối `freeton-engine` với Kotlin `FreetonBridgePlugin` trên Android |
| `rust/freeton-app/` | Giao diện `egui`/`eframe` cũ (legacy, giữ lại trong Cargo workspace để tham khảo; không còn đóng gói vào bộ cài v3.4.x) |
| `rust/scripts/build_windows.ps1` | Script tổng hợp Windows: stage WireGuard DLL, chạy test, build Flutter + Rust, đóng gói NSIS và cập nhật `version-rust.json` |
| `rust/scripts/build_android.ps1` | Script build Android cục bộ: chạy test, biên dịch `libfreeton_android.so` qua `cargo-ndk`, build APK release và sinh `.sha256` |
| `rust/installer/freeton.nsi` | Script cài đặt và gỡ cài đặt NSIS x64 cho Windows |
| `games-catalog.json` | Danh mục máy chủ Game Mode động gắn nhãn nền tảng (`pc` / `mobile`) dùng chung cho Windows và Android |
| `version-rust.json` | Manifest phát hành cho kênh Windows desktop v3.x (hiện tại `3.4.1`) |
| `version-android.json` | Manifest phát hành cho kênh Android (hiện tại `3.4.1`, `versionCode = 2`) |
| `version.json` | Manifest legacy v2.4.3 (giữ lại cho người dùng v2.x cũ) |
| `browser-extension/` | Mã nguồn chung và script đóng gói extension Manifest V3 cho Chromium và Firefox |
| `website/` | Trang web tĩnh giới thiệu dự án đa nền tảng (tự deploy qua [`.github/workflows/static.yml`](.github/workflows/static.yml)) |
| `.github/workflows/` | CI/CD GitHub Actions: [`android-build.yml`](.github/workflows/android-build.yml) (validate, test, build APK) và [`static.yml`](.github/workflows/static.yml) (deploy GitHub Pages) |
| `dist/` | Thư mục chứa bộ cài, APK, extension và checksum sau khi build (git-ignored) |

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

1. Kiểm tra đồng bộ phiên bản giữa `rust/Cargo.toml`, `rust/freeton-core/src/lib.rs` và `flutter/pubspec.yaml`.
2. Clone và xác minh commit tag `v1.1.1` của `wireguard-windows` vào `rust/build/wireguard-windows/`, chạy `embeddable-dll-service\build.bat` và stage `tunnel.dll` vào `rust/assets/bin/tunnel.dll`.
3. Tải và kiểm tra SHA-256 gói `wireguard-nt-1.1.zip`, giải nén `amd64/wireguard.dll` vào `rust/assets/bin/wireguard.dll`.
4. Chạy kiểm thử (`cargo test --manifest-path rust/Cargo.toml --workspace`, `flutter analyze --no-fatal-infos`, `flutter test`), sau đó build release `freeton-service`, `freeton-bridge` và `flutter build windows --release`.
5. Biên dịch [`rust/installer/freeton.nsi`](rust/installer/freeton.nsi) bằng `makensis.exe` để xuất ra `dist/FreetonVPN-Setup-x64.exe`, `dist/FreetonVPN-Setup-x64.exe.sha256` và cập nhật [`version-rust.json`](version-rust.json) với `file_size_bytes` và `sha256` chính xác.

#### 2. Android (APK — `arm64-v8a` & `armeabi-v7a`)

Yêu cầu:

- **Flutter SDK**, **JDK 21**, **Android SDK & NDK** (`ANDROID_HOME` hoặc `ANDROID_SDK_ROOT` đã thiết lập)
- **Rust toolchain** với targets `aarch64-linux-android` & `armv7-linux-androideabi` và công cụ `cargo-ndk`

Build cục bộ trên Windows (PowerShell):

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\rust\scripts\build_android.ps1
```

Script [`rust/scripts/build_android.ps1`](rust/scripts/build_android.ps1) sẽ chạy test Rust + Flutter, biên dịch `libfreeton_android.so` vào `flutter/android/app/src/main/jniLibs/`, build release APK và xuất ra `dist/android/FreetonVPN-android-release.apk` kèm tệp `.sha256` (có thể truyền `-IncludeX86_64` để thêm kiến trúc giả lập). Trên CI, workflow [`.github/workflows/android-build.yml`](.github/workflows/android-build.yml) thực hiện kiểm thử đầy đủ (gồm cả Kotlin unit test) và đóng gói APK trên Ubuntu.

#### 3. Browser Extension (Chromium & Firefox)

```powershell
npm ci --prefix .\browser-extension
.\browser-extension\build.ps1
```

Thư mục giải nén và file ZIP được xuất ra `dist/browser-extension/` (`chromium/`, `Freeton-Browser-VPN-chromium.zip`, `firefox/`, `Freeton-Browser-VPN-firefox.zip`). Xem hướng dẫn nạp cục bộ tại [`browser-extension/README.md`](browser-extension/README.md).

</details>

## Giấy phép

Freeton VPN được phát hành theo giấy phép **GNU General Public License v3.0 hoặc mới hơn (`GPL-3.0-or-later`)** — xem toàn văn tại [`LICENSE`](LICENSE).

Các thư viện và thành phần bên thứ ba đi kèm giữ nguyên giấy phép gốc của chúng (ví dụ: `wireguard-windows` theo MIT, `com.wireguard.android:tunnel` theo Apache-2.0, `openpgp` theo LGPL-3.0+, và tệp nhị phân dựng sẵn `wireguard.dll` theo WireGuardNT Prebuilt Binaries License).

## Tuyên bố pháp lý

Freeton VPN là dự án mã nguồn mở độc lập, không thuộc sở hữu, không liên kết và không được ủy quyền hay tài trợ bởi Proton AG, Proton VPN hoặc Cloudflare. Phần mềm được cung cấp nguyên trạng (*as-is*).
