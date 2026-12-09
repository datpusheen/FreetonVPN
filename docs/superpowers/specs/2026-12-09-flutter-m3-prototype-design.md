# Freeton VPN — Flutter Material 3 Core Prototype Design

**Status:** Draft (Awaiting Approval)  
**Date:** 2026-12-09  
**Branch:** `exp/flutter-m3`

---

## 1. Intent & Why

Freeton VPN (`v3.3.0`) currently renders a custom Material Design 3 dark UI in Rust using `eframe`/`egui` (`rust/freeton-app/src/ui/m3.rs`). Even with hand-tuned tonal palettes, animations, and vector icons, several subtle details—ripple physics, scroll momentum, typography weight/metrics, elevation surface tint, switch/dialog transitions—still feel slightly "off" compared to a genuine Android Material 3 app.

The user wants a **low-commitment prototype on an isolated branch (`exp/flutter-m3`)** to experience and evaluate **real Flutter Material 3 (`useMaterial3: true`)** driving **real VPN connections**, keeping the familiar Freeton vertical layout for a 1:1 comparison before deciding whether to migrate off `egui` permanently.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **Genuine Material 3 UI (`flutter/`):** Build a Windows desktop Flutter app (`useMaterial3: true`) keeping the familiar compact vertical Freeton layout (`400×640` logical px, `(our call)`) with real Android-grade Material 3 widgets, ripples (`InkSparkle`), transitions, and typography.
- **Real End-to-End VPN Functionality:** Reuse `freeton-core` and the installed `FreetonVPNService` (`\\.\pipe\FreetonVPNService`) so the prototype performs real Proton SRP/2FA login, server fetching/caching, multi-threaded Win32 ICMP ping scanning, Cloudflare WARP activation/probing, WireGuard tunnel connect/disconnect, live tunnel verification & session timer, and exit IP resolution.
- **Core Screens & Customization:** Implement the core experience:
  1. **Home** (Status + Toggle card, Service Unavailable banner, interactive 3D Orthographic Globe, Selected Server card)
  2. **Server Drawer** (`"Danh sách máy chủ"` with search bar, quick-filter chips, sort selector, virtualized server list including WARP)
  3. **Login / SRP / 2FA**
  4. **Settings** (4 M3 themes: Teal, Purple, OLED, System accent; `"Hiệu ứng chuyển động (Animations)"` toggle)
  5. **Accounts** (Proton VPN account status/login/logout + Cloudflare WARP 1-click activate/remove)
- **Zero Disruption to Existing App:** Leave `rust/freeton-core`, `rust/freeton-service`, and `rust/freeton-app` working so `egui` (`FreetonVPN.exe`) and Flutter can be launched and compared side-by-side.

### Non-Goals (Deferred from This Core Slice)
- Game Mode (3-step benchmark UI)
- Embedded WebView2 CAPTCHA window
- System Tray icon, tray menu, and hide-to-tray lifecycle
- Single-instance Win32 mutex / window restore
- Auto-updater (`updater.rs`)
- Full Settings fields (DNS, Port, WireGuard keys/expiration/import `.conf`, LAN bypass, Excluded IPs, Startup registry toggle, Debug logs, Dev mode tap tracker)
- About, ErrorDetail, ServiceRepair, and LogoutConfirm standalone dialogs (simple inline/M3 `AlertDialog` confirmations where needed are fine)
- NSIS installer packaging (`rust/scripts/build_windows.ps1`, `rust/installer/freeton.nsi`)

### Anti-Goals
- **No core rewrite in Dart:** Do not reimplement Proton SRP, OpenPGP, Win32 ICMP ping, Windows Credential Manager, or WireGuard conf validation in Dart.
- **No mocked VPN state:** Clicking the switch or a country/server must trigger a real `FreetonVPNService` tunnel and real handshake/DNS verification.
- **No credential/config clobbering:** Never overwrite unrelated fields in `ClientConfig` (`private_key`, `public_key`, `expiration`, `address`, `dns`, `port`, `allow_lan_access`, `excluded_ips`, `auto_check_update`, `debug_mode`, `custom_update_url`). Theme/animation updates must read-modify-write `ClientConfig`.

---

## 3. Environment & Constraints

- **Target OS:** Windows 10/11 x64.
- **Installed Tooling:** Rust stable (`cargo`/`rustc`), Visual Studio 2022 BuildTools (`MSVC 14.44` + `CMake`).
- **Missing Prerequisite (`our call`):** Flutter SDK is not currently installed on the machine. During implementation setup, install the official Flutter stable Windows SDK to `C:\src\flutter` and add `C:\src\flutter\bin` to the user `PATH`, verifying `flutter doctor` passes for Windows desktop development.
- **`FreetonVPNService` Dependency:** Real VPN tunneling depends on the already-installed privileged Windows service `FreetonVPNService` listening on `\\.\pipe\FreetonVPNService`. If the service is stopped or not installed, the Flutter app must still launch, show an M3 warning card, and allow login, server browsing, globe interaction, and theme switching without crashing.
- **CAPTCHA Fallback (`our call`):** Because WebView2 CAPTCHA is out of scope for this prototype, if a fresh Proton SRP login returns `LoginOutcome::NeedsHumanVerification` (Proton API code `9001`), `freeton-bridge` returns a structured `login_captcha_required` event telling the user to sign in once via the existing `egui` Freeton VPN app—whose saved session in Windows Credential Manager (`proton-node-checker` / `active-account`) is shared automatically with `freeton-bridge`.
- **Single-Run Discipline (`our call`):** The prototype does not create the `Local\FreetonVPN_SingleInstance` mutex, allowing the user to run the existing `egui` app and Flutter prototype separately for comparison (though both should not attempt to toggle the single `FreetonVPNService` tunnel simultaneously).

---

## 4. Approaches Considered

Three ways to connect a 100% Flutter Material 3 UI (`flutter/`) to the existing Rust core (`freeton-core` + `FreetonVPNService`) were evaluated (a full Dart rewrite of `freeton-core` was rejected upfront as disproportionate cost with zero UI benefit):

1. **Approach 1 (Selected): Flutter UI + Rust JSON-Lines Sidecar (`rust/freeton-bridge`)**
   - Add a lightweight binary crate `rust/freeton-bridge` (`freeton-bridge.exe`) in the existing Cargo workspace that wraps `freeton-core` and `\\.\pipe\FreetonVPNService` over UTF-8 newline-delimited JSON (`stdin`/`stdout`).
   - *Trade-offs:* Adds one small helper process (~5–10 MB RAM) alongside the Flutter process. In return, it requires zero LLVM/Clang/codegen setup, avoids modifying Flutter's CMake build for Rust linking, gives instant `flutter run -d windows` hot-reload/hot-restart while tuning Material 3 details, and isolates transport behind a single Dart service interface that can later swap to FFI.
2. **Approach 2: In-Process DLL via `flutter_rust_bridge`**
   - Compile `freeton-core` into a `cdylib` (`freeton-ffi.dll`) with auto-generated Dart bindings.
   - *Trade-offs:* Cleanest single-process architecture for a permanent migration, but heavy setup (`flutter_rust_bridge_codegen`, LLVM/Clang, CMake integration) and slower iteration for a trial branch.
3. **Approach 3: Manual C-FFI DLL (`dart:ffi` + JSON Strings)**
   - Export manual `extern "C"` functions passing JSON strings over `dart:ffi`.
   - *Trade-offs:* Single-process without codegen, but requires manual C memory management, CMake DLL bundling, and careful Tokio lifecycle handling across Flutter Hot Restart.

---

## 5. Architecture & Protocol Design

### 5.1 Repository Layout on `exp/flutter-m3`
- `rust/Cargo.toml` — add `"freeton-bridge"` to `[workspace].members`.
- `rust/freeton-bridge/` — new Rust binary crate (`freeton-bridge.exe`) depending on `freeton-core`, `tokio`, `serde`, `serde_json`, `tracing`, `tracing-subscriber`, and `uuid` (or monotonic atomic IDs for in-memory pending 2FA sessions).
- `flutter/` — new Flutter Windows desktop project (`freeton_flutter`), including `website/assets/images/logo.png` declared in `pubspec.yaml` assets.
- `rust/freeton-core/`, `rust/freeton-service/`, `rust/freeton-app/` — **untouched** (unless a read-only visibility tweak is strictly necessary; current inspection shows needed symbols in `freeton-core` are already `pub`).

### 5.2 Sidecar Lifecycle & Executable Discovery (`our call`)
- On startup, Flutter spawns `freeton-bridge.exe` with `ProcessStartMode.normal` (console hidden / `runInShell: false`; `freeton-bridge` does not open a console window when spawned as child process with piped stdio) and attaches line-buffered UTF-8 decoders to `stdout`/`stderr`.
- **Binary resolution order** so both `flutter run -d windows` and built `Release` bundles work out of the box:
  1. `FREETON_BRIDGE_PATH` environment variable (if set and exists).
  2. Sibling `freeton-bridge.exe` next to `Platform.resolvedExecutable`.
  3. Repo dev fallback relative to repo root / working directory: `rust/target/debug/freeton-bridge.exe` or `rust/target/release/freeton-bridge.exe`.
- **Logging:** All `tracing` logs from `freeton-bridge` go strictly to `stderr` (never `stdout`, which is reserved exclusively for NDJSON `BridgeEvent` lines).
- **Shutdown (`our call`):** When Flutter exits (or closes `stdin` on dispose), `freeton-bridge` detects `stdin` EOF and exits cleanly. In this prototype, closing Flutter does **not** send `ServiceRequest::ShutdownTunnelOnExit`—the user disconnects explicitly via the UI switch so background testing stays predictable.
- **Hot Restart safety (`our call`):** If Flutter hot-restarts, disposing the old controller kills/closes the previous `freeton-bridge` child cleanly and starts a fresh `freeton-bridge` + `init` handshake.

### 5.3 NDJSON Bridge Protocol (`stdin` / `stdout`)

Every message is a single JSON object terminated by `\n` with a `"type"` discriminator (`#[serde(tag = "type", rename_all = "snake_case")]`).

#### Commands (`Dart -> Rust`)
| Command | Payload Fields | Behavior |
|---|---|---|
| `init` | *(none)* | Loads `ClientConfig`, `read_windows_accent_color()`, `read_windows_geo_country_code()`, active Proton account (`load_auth_session()` — account string only), cached servers (`ServerCacheManager`), `load_warp_profile()`, and queries `ServiceRequest::Status` over `\\.\pipe\FreetonVPNService`. Emits `init_state`. |
| `srp_login` | `username: String`, `password: String`, `two_factor: String`, `pending_session_id: Option<String>` | Executes `ProtonClient` SRP login (or submits 2FA using the in-memory `StoredAuthSession` referenced by `pending_session_id`). Saves authenticated session to `WindowsCredentialStore` and emits `login_status`, `login_needs_two_factor`, `login_success`, `login_captcha_required`, or `login_error`. |
| `logout` | *(none)* | **(our call):** Refuses with warning `error` if mid-connect (`Connecting`); if a Proton tunnel is active (`Verifying`/`Connected`/`Unverified` and not WARP), sends `ServiceRequest::Disconnect` first (leaves an active WARP tunnel untouched). Deletes only `KEYRING_SERVICE_SRP` entries (`active-account` and session key—**never** calling `CredentialStore::clear_all_sessions()` which wipes `ClientConfig`), clears `servers_cache.json` (`ServerCacheManager::clear`), and read-modify-writes `ClientConfig` to clear `private_key`, `public_key`, and `expiration` **only when `expiration > 0`** (preserving manually imported static `.conf` keys where `expiration == 0`, all user prefs/network settings, and `WarpProfile`). Emits `logged_out` (with refreshed `servers` containing WARP if still active). |
| `scan_servers` | `fetch_location: bool` | If `!is_logged_in` and a saved `WarpProfile` exists **(our call, matching `egui`)**, runs `probe_warp_pop_and_ping`, saves the updated `WarpProfile`, and emits `scan_complete` with `[wp.to_server_node()]`. If `!is_logged_in` and no `WarpProfile` exists, emits `scan_needs_login`. When logged in, refreshes Proton logical servers (`fetch_logical_servers`, refreshing token if needed; falls back to cached list on transient API failure), appends active WARP `ServerNode` via `WarpProfile::to_server_node()` if present, runs Win32 ICMP `ping_servers`, updates cache, optionally fetches `/vpn/v1/location` (`UserLocation`). Emits `scan_progress`, `scan_complete`, `scan_needs_login`, or `scan_error`. |
| `connect` | `server: ServerNode` | If `is_warp_server(&server)`, loads `WarpProfile` and calls `validate_and_build_warp_conf`; otherwise ensures Proton WireGuard key via `ProtonClient` (if expired/missing) and calls `validate_and_build_conf` using current `ClientConfig` (`dns`, `port`, `address`, `allow_lan_access`, `excluded_ips`). Sends `ServiceRequest::Connect(spec)` to `FreetonVPNService`, polls handshake/DNS verification updates, emits `tunnel_state` transitions, and once verified fetches exit IP (`fetch_public_ip`) and emits `tunnel_state` with `live_public_ip`. |
| `disconnect` | *(none)* | Sends `ServiceRequest::Disconnect` to `FreetonVPNService` and emits updated `tunnel_state`. |
| `refresh_status` | *(none)* | Sends `ServiceRequest::Status` to `FreetonVPNService`, emits `service_health` + `tunnel_state`. |
| `update_ui_prefs` | `ui_theme: Option<UiThemeMode>`, `animations_enabled: Option<bool>` | Loads `ClientConfig` from `WindowsCredentialStore`, updates only the provided UI fields, saves back, and emits `prefs_updated`. |
| `warp_register` | *(none)* | Calls `register_warp_profile()`, `probe_warp_pop_and_ping()`, and `save_warp_profile()`, then emits `warp_updated`. |
| `warp_delete` | *(none)* | Calls `delete_warp_profile()`, then emits `warp_updated { warp: null }`. |

#### Events (`Rust -> Dart`)
- `init_state`: `{ is_logged_in, account, ui_theme, animations_enabled, windows_accent_rgb?: [u8, u8, u8], user_location: { country?, lat, lon }, servers: ServerNode[], warp?: WarpSummary, service_health, tunnel_state }`
- `service_health`: `{ healthy: bool, error?: String }`
- `tunnel_state`: `{ status: "disconnected" | "connecting" | "verifying" | "connected" | "unverified", active_tunnel?: ActiveTunnelInfo, reason?: String, live_public_ip?: String }`
- `login_status`: `{ text: String, level: "info" | "warning" | "success" | "error" }`
- `login_needs_two_factor`: `{ account: String, pending_session_id: String }`
- `login_success`: `{ account: String }`
- `login_captcha_required`: `{ message: String }`
- `login_error`: `{ title: String, message: String, detail: String }`
- `logged_out`: `{ servers: ServerNode[] }` *(empty unless a `WarpProfile` remains active)*
- `scan_progress`: `{ text: String }`
- `scan_complete`: `{ servers: ServerNode[], user_location?: UserLocation, from_cache: bool, warning?: String }`
- `scan_needs_login`: `{ message: String }`
- `scan_error`: `{ message: String, detail: String }`
- `prefs_updated`: `{ ui_theme: UiThemeMode, animations_enabled: bool }`
- `warp_updated`: `{ warp?: WarpSummary, server_node?: ServerNode, error?: String }`
- `error`: `{ command?: String, message: String }`

*Note on `WarpSummary` (`our call`):* Contains only display-safe fields (`display_brand`, `is_warp_plus`, `account_id`, `colo`, `country`, `city`, `ping_ms`).

### 5.4 Security Boundary
- `freeton-bridge` **never** serializes or logs passwords, Proton `access_token` / `refresh_token` / `uid`, `StoredAuthSession`, or WireGuard/WARP `private_key` over `stdout` or `stderr`.
- Pending 2FA `StoredAuthSession` objects remain strictly inside an in-memory map in `freeton-bridge` keyed by an opaque `pending_session_id`.

---

## 6. Flutter Material 3 UI & Interaction Design

### 6.1 Window & App Chrome (`our call`)
- **Window dimensions:** `400×640` logical pixels via `window_manager` (fixed non-resizable or compact vertical constraint matching `390×610` `egui` flyout proportions while giving Flutter M3 widgets slightly better breathing room).
- **Frameless custom M3 titlebar (shared shell, `(our call)`):** Uses `TitleBarStyle.hidden` with `DragToMoveArea` across a persistent `48px` top app bar rendered above **all** root views (Login, Home, Server Drawer—matching `egui`'s `render_top_bar`), so users without a Proton account can open **Accounts** from Login to activate Cloudflare WARP or open **Settings** at any time:
  - Left: `logo.png` (`26×26`), `"Freeton VPN"` (`titleMedium` semi-bold), `"by pishun"` (`labelSmall`).
  - Right: M3 `IconButton`s (`Icons.refresh_rounded` with smooth rotation while scanning, `Icons.person_outline_rounded` with active-provider badge dot, `Icons.settings_outlined`, `Icons.remove_rounded` minimize, `Icons.close_rounded` close).

### 6.2 Material 3 Theming
- Built with `ThemeData(useMaterial3: true, brightness: Brightness.dark, splashFactory: InkSparkle.splashFactory)`.
- Four presets matching `UiThemeMode`:
  1. `teal` (`"Xanh ngọc"`): `surface #0E1513`, `surfaceContainerLow #161D1B`, `surfaceContainer #1A211F`, `surfaceContainerHigh #252B2A`, `primary #80D5C6`, `onPrimary #003730`, `primaryContainer #005047`, `onPrimaryContainer #9CF2E2`.
  2. `purple` (`"Tím"`): `surface #131218`, `surfaceContainerLow #1B1A21`, `surfaceContainer #201E26`, `surfaceContainerHigh #2A2832`, `primary #CFBCFF`, `onPrimary #381E72`, `primaryContainer #4F378B`, `onPrimaryContainer #E9DDFF`.
  3. `oled` (`"OLED"`): `surface #000000`, `surfaceContainerLow #0B0F0E`, `surfaceContainer #111716`, `surfaceContainerHigh #1A2220`, `primary #80D5C6`, `primaryContainer #004D44`.
  4. `system` (`"Windows"`): `ColorScheme.fromSeed(seedColor: Color.fromARGB(255, r, g, b), brightness: Brightness.dark)` from `windows_accent_rgb` (falling back to `teal` if null).
- When `animations_enabled == false`, `AnimatedContainer` / `AnimatedSwitcher` / page transition durations clamp to `Duration.zero` and the Globe stops its idle rotation.

### 6.3 Screens & Flows (1:1 Familiar Layout)

1. **Home View**
   - **Merged Protection Status Card:** `AnimatedContainer` (`borderRadius: 24`, tonal surface switching between `surfaceContainer`, `warningContainer`, and `primaryContainer`), displaying:
     - Status headline (`"CHƯA BẬT VPN"`, `"ĐANG KẾT NỐI..."`, `"ĐANG NGẮT KẾT NỐI..."`, `"ĐÃ KẾT NỐI"`, `"VPN CHƯA XÁC MINH"`).
     - Status pill badge with live `HH:MM:SS` timer when connected (`Timer.periodic(1s)`).
     - Multi-line subtitle (`"Gạt công tắc hoặc chạm quốc gia trên địa cầu"`, or exit IP + endpoint `entry_ip:port • address`).
     - Genuine Material 3 `Switch` on the right (`Switch` disabled/busy-guarded while mid-transition, or triggers connect/disconnect).
   - **Conditional Service Warning Banner:** Shown above/below the card when `service_health.healthy == false`, styled with M3 `errorContainer` / `warningContainer` tonal card and a `"Thử kiểm tra lại"` `TextButton` calling `refresh_status`.
   - **Interactive 3D Orthographic Globe (`CustomPainter`):**
     - Ported from `rust/freeton-app/src/ui/globe.rs` + `globe_data.rs` land dot matrix and country coordinates.
     - Supports drag-to-rotate with inertia, slow idle spin when unlocked (`~6 deg/s`), auto-recenter after idle delay, user-origin blue marker (`#38BDF8`), Proton country markers colored by best ping (`<80ms` green, `<180ms` yellow, `>=180ms` red), Cloudflare WARP orange marker (`#F6821F`, offset `+2.2°` longitude when near a Proton marker), animated great-circle flight arc + landing pulse on connect, and tapping any country marker to immediately select & connect its best server.
   - **Selected Server Bottom Card:** M3 tonal card (`borderRadius: 20`) showing selected country flag/code + server name (or `"Tự động chọn tốt nhất"` / WARP label), ping & load pill badges, and `Icons.chevron_right_rounded`. Tapping pushes the **Server Drawer** route.

2. **Server Drawer View (`"Danh sách máy chủ"`)**
   - Pushed via Material 3 route transition (`FadeThrough` / slide).
   - M3 `AppBar`-style header with `Icons.arrow_back_rounded` and `"Danh sách máy chủ"`.
   - M3 `SearchBar` (`"Tìm server, thành phố, quốc gia..."`) with clear icon button.
   - Horizontal `SingleChildScrollView` row of `FilterChip`s (`"Tất cả"`, `"Singapore"`, `"Nhật Bản"`, `"Hoa Kỳ"`, `"Hà Lan"`) + M3 `DropdownMenu` / segmented popup for sort mode (`"Tối ưu"`, `"Ping"`, `"Tải"`, `"A-Z"`).
   - Virtualized `ListView.builder` of M3 `Card` / `InkWell` server rows (including WARP card when active) with semantic ping (`ms`) and load (`%`) color pills, plus active/selected highlight (`primaryContainer`). Tapping a row selects it, pops back to Home, and triggers `connect`.

3. **Login / SRP / 2FA View**
   - Shown automatically at startup only when neither Proton session nor `WarpProfile` is active, or when the user clicks `"Đăng nhập"` from Accounts.
   - Because the shared M3 titlebar stays visible, a user with no Proton account can tap the Accounts icon (`Icons.person_outline_rounded`) directly from Login to activate Cloudflare WARP (which immediately unlocks Home). When a `WarpProfile` is already active and Login was opened from Accounts, show a `"Quay lại"` `TextButton` to return to Home **(our call)**.
   - Hero card with `logo.png`, `"Freeton VPN"`, `"by pishun • WireGuard Client"`, and Credential Manager notice banner.
   - M3 outlined/filled `TextField`s for Proton username/email and password (with visibility toggle), optional 2FA input state when `login_needs_two_factor` arrives, `FilledButton` (`"Đăng nhập"`), loading indicator, and inline error / CAPTCHA fallback card.

4. **Settings & Accounts Sheets/Dialogs (`showModalBottomSheet` / `showDialog`)**
   - **Settings (`"Cài đặt giao diện"`):** Live-preview M3 choice chips for the 4 theme presets (`Xanh ngọc`, `Tím`, `OLED`, `Windows`) and a `SwitchListTile` for `"Hiệu ứng chuyển động (Animations)"`. Changes preview immediately and persist via `update_ui_prefs`.
   - **Accounts (`"Tài khoản & Nguồn VPN"`):**
     - **Proton VPN card:** Shows active account email + `"Đăng xuất"` `OutlinedButton`, or `"Đăng nhập"` `FilledButton.tonal`.
     - **Cloudflare WARP card:** Shows active status (`Cloudflare WARP` / `WARP+`, colo, ping) + `"Tạo khóa mới"` / `"Xóa"`, or `"Kích hoạt tự động"` `FilledButton.tonal` when inactive.

---

## 7. What's Left to the Builder

- Exact Dart state management choice (`ChangeNotifier` / `ValueNotifier` provider pattern) and internal folder layout under `flutter/lib/`.
- Exact Flutter package versions (`window_manager`, etc.) compatible with the installed stable Flutter SDK.
- Exact module split inside `rust/freeton-bridge/src/` (`main.rs`, `protocol.rs`, `handlers.rs`, etc.) and automated unit/integration tests for both `freeton-bridge` JSON serialization/handlers and Flutter widget/theme/globe math tests.

---

## 8. Evaluation Criteria ("Ổn" Checklist)

After building the release Windows bundle, evaluate side-by-side against `egui` `FreetonVPN.exe` (`v3.3.0`) on:
1. **Material 3 Fidelity:** Do ripples, scroll physics, switch bounce/thumb animation, surface tonal layering, typography, and route transitions genuinely feel like an Android Material 3 app?
2. **Real-World Functionality:** Do Proton login/session restore, ICMP server scan, WARP activation, 3D Globe interaction, and real WireGuard connect/disconnect via `FreetonVPNService` work reliably?
3. **Resource & Footprint Comparison (measured post-build):**
   - Idle RAM (`flutter` + `freeton-bridge.exe`) vs `egui` (`FreetonVPN.exe`)
   - Cold startup time to interactive Home screen
   - Total release folder size (`flutter/build/windows/x64/runner/Release/` + `freeton-bridge.exe`)
