# Freeton VPN — Flutter Material 3 Core Prototype Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a working Windows desktop Flutter Material 3 core prototype (`flutter/` + `rust/freeton-bridge`) on branch `exp/flutter-m3` backed by `freeton-core` and `FreetonVPNService`, ready for 1:1 UX and footprint comparison against `egui` (`FreetonVPN.exe`).

**Architecture:** Keep `freeton-core` and `FreetonVPNService` untouched in Rust, expose them through a lightweight NDJSON stdin/stdout sidecar (`rust/freeton-bridge`), and build a genuine Material 3 (`useMaterial3: true`) Windows Flutter app (`flutter/`) keeping Freeton's compact `400×640` vertical layout across Home (status card + 3D Globe), Server Drawer, Login/2FA, Settings, and Accounts/WARP.

**Tech Stack:** Rust (`freeton-core`, `tokio`, `serde`, `serde_json`, `tracing`, `tracing-subscriber`), Flutter stable (`E:\flutter`, Windows x64, `useMaterial3: true`, `window_manager`).

**Spec:** [2026-12-09-flutter-m3-prototype-design.md](file:///E:/proton-node-checker/docs/superpowers/specs/2026-12-09-flutter-m3-prototype-design.md)

## Global Constraints

- Target OS is Windows 10/11 x64; `rust/Cargo.toml` uses workspace version `3.3.0`, edition `2021`.
- `rust/freeton-core/`, `rust/freeton-service/`, and `rust/freeton-app/` remain untouched and functional.
- Flutter stable SDK is installed at `E:\flutter` with `E:\flutter\bin` on the user `PATH` (skip installation if already present there).
- `freeton-bridge` uses UTF-8 NDJSON over `stdin`/`stdout` only (`tracing` logs strictly to `stderr`) and never serializes or logs passwords, Proton tokens, `StoredAuthSession`, or WireGuard/WARP `private_key`.
- `ClientConfig` mutations always read-modify-write; `logout` never calls `CredentialStore::clear_all_sessions()` and clears WireGuard key fields only when `expiration > 0`.
- Window is frameless `400×640` logical pixels with a shared `48px` Material 3 titlebar (`logo.png`, `"Freeton VPN"`, `"by pishun"`, Refresh, Accounts, Settings, Minimize, Close) visible across Login, Home, and Server Drawer.
- Material 3 uses `useMaterial3: true`, `Brightness.dark`, `InkSparkle.splashFactory`, the 4 presets (`teal`, `purple`, `oled`, `system`), and zero-duration transitions / paused idle globe spin when `animations_enabled == false`.

## Review Focus

1. Malformed or unknown NDJSON command lines on `freeton-bridge` stdin emit a structured `error` event and keep processing subsequent commands (pinned in Task 1).
2. `logout` preserves `ClientConfig` prefs/network fields, static `.conf` keys (`expiration == 0`), and `WarpProfile`, while clearing `KEYRING_SERVICE_SRP`, `servers_cache.json`, and dynamic Proton keys (`expiration > 0`), and disconnects an active Proton tunnel without touching an active WARP tunnel (pinned in Task 2).
3. `scan_servers` when `!is_logged_in` and `WarpProfile` exists probes WARP PoP/ping and emits `scan_complete` with `[warp_node]` instead of `scan_needs_login` (pinned in Task 2).
4. Unreachable/stopped `FreetonVPNService` Named Pipe emits `service_health { healthy: false }` cleanly without panicking, and Flutter Home displays the M3 warning banner with `"Thử kiểm tra lại"` (pinned in Task 2 & Task 6).
5. Chunked/partial UTF-8 NDJSON stdout frames, stray non-JSON lines, or unexpected `freeton-bridge` exit do not crash `ProcessBridgeClient` and surface recoverable error state (pinned in Task 4).

---

## File Structure

- Modify: `rust/Cargo.toml` — add `"freeton-bridge"` workspace member.
- Create: `rust/freeton-bridge/Cargo.toml` — binary crate manifest depending on `freeton-core`, `tokio`, `serde`, `serde_json`, `tracing`, `tracing-subscriber`.
- Create: `rust/freeton-bridge/src/protocol.rs` — NDJSON `BridgeCommand`, `BridgeEvent`, `WarpSummary`, `ServiceHealthPayload`, `TunnelStatePayload`, `UserLocationPayload`, `NoticeLevelPayload`.
- Create: `rust/freeton-bridge/src/pipe.rs` — `PipeTransport` trait + `NamedPipeTransport` for `\\.\pipe\FreetonVPNService`.
- Create: `rust/freeton-bridge/src/handlers.rs` — `BridgeState` (with in-memory `pending_2fa` map) and async command execution against `freeton-core` + `PipeTransport`.
- Create: `rust/freeton-bridge/src/main.rs` — stderr tracing init + `run_ndjson_loop` reading stdin commands and writing stdout JSON events.
- Create: `flutter/` — Flutter Windows desktop project (`pubspec.yaml`, `assets/logo.png`, `lib/`, `test/`).
- Create: `flutter/lib/theme/freeton_theme.dart` — `FreetonThemeMode`, `FreetonExtraColors`, `buildFreetonTheme`.
- Create: `flutter/lib/bridge/models.dart` — immutable Dart data models & JSON codecs matching `protocol.rs` + `ServerNode` camelCase fields.
- Create: `flutter/lib/bridge/bridge_client.dart` — `BridgeTransport` + `ProcessBridgeClient` (binary resolution, NDJSON framing, clean disposal).
- Create: `flutter/lib/state/app_controller.dart` — `AppController extends ChangeNotifier` managing auth, servers, WARP, tunnel state, 1s timer, and theme prefs.
- Create: `flutter/lib/globe/globe_data.dart` — land dot coordinates & country fallback coordinates ported from `rust/freeton-app/src/ui/globe_data.rs`.
- Create: `flutter/lib/globe/globe_math.dart` — orthographic 3D projection, country marker grouping, WARP `+2.2°` lon de-overlap, hit testing.
- Create: `flutter/lib/globe/globe_widget.dart` — `GlobeWidget` + `CustomPainter` (inertia drag, auto-recenter, flight arc, landing pulse, tap-to-connect).
- Create: `flutter/lib/ui/app_shell.dart` — frameless `48px` M3 titlebar + root navigation host (`LoginScreen` / `HomeScreen`).
- Create: `flutter/lib/ui/status_card.dart` — `StatusCard` tonal `AnimatedContainer` + `HH:MM:SS` badge + M3 `Switch`.
- Create: `flutter/lib/ui/home_screen.dart` — `HomeScreen` (status card, conditional service warning banner, `GlobeWidget`, selected server card).
- Create: `flutter/lib/ui/server_drawer_screen.dart` — `ServerDrawerScreen` (M3 `SearchBar`, `FilterChip` pills, sort selector, `ListView.builder` server/WARP cards).
- Create: `flutter/lib/ui/login_screen.dart` — `LoginScreen` (brand hero, email/password/2FA fields, CAPTCHA fallback banner, WARP-active `"Quay lại"` button).
- Create: `flutter/lib/ui/settings_sheet.dart` — `SettingsSheet` (4 theme chips with live preview + `"Hiệu ứng chuyển động (Animations)"` switch).
- Create: `flutter/lib/ui/accounts_sheet.dart` — `AccountsSheet` (Proton status/login/logout card + Cloudflare WARP register/delete card).
- Modify: `flutter/lib/main.dart` — `window_manager` `400×640` setup + `MaterialApp` wired to `AppController`.
- Create: `flutter/scripts/build_windows_prototype.ps1` — release build & sidecar bundling script.
- Create: `flutter/test/{theme_test,bridge_client_test,app_controller_test,globe_math_test,home_screen_test,screens_test}.dart`.

---

### Task 1: `rust/freeton-bridge` Crate Scaffold, NDJSON Protocol & Stdin/Stdout Loop

**Files:**
- Modify: `rust/Cargo.toml:1-8`
- Create: `rust/freeton-bridge/Cargo.toml`
- Create: `rust/freeton-bridge/src/protocol.rs`
- Create: `rust/freeton-bridge/src/main.rs`

**Interfaces:**
- Consumes: `freeton_core::api::{ServerNode, UserLocation}`, `freeton_core::storage::UiThemeMode`, `freeton_core::warp::WarpProfile`, `freeton_core::wg::{ActiveTunnelInfo, TunnelHealthState}`.
- Produces: `BridgeCommand`, `BridgeEvent`, `WarpSummary`, `ServiceHealthPayload`, `TunnelStatePayload`, `UserLocationPayload`, `NoticeLevelPayload`, `run_ndjson_loop`.

- [ ] **Step 1: Add `freeton-bridge` to `rust/Cargo.toml` and create `rust/freeton-bridge/Cargo.toml`**

Depend on `freeton-core = { path = "../freeton-core" }`, `serde = { version = "1.0", features = ["derive"] }`, `serde_json = "1.0"`, `tokio = { version = "1", features = ["io-util", "macros", "net", "rt", "rt-multi-thread", "sync", "time"] }`, `tracing = "0.1"`, `tracing-subscriber = "0.3"`.

- [ ] **Step 2: Write failing tests in `rust/freeton-bridge/src/protocol.rs` and `src/main.rs`**

```rust
#[test]
fn bridge_command_and_event_serde_roundtrip() {
    let cmd: BridgeCommand = serde_json::from_str(
        r#"{"type":"update_ui_prefs","ui_theme":"oled","animations_enabled":false}"#,
    ).unwrap();
    assert!(matches!(cmd, BridgeCommand::UpdateUiPrefs { ui_theme: Some(UiThemeMode::Oled), animations_enabled: Some(false) }));
    let ev = BridgeEvent::ServiceHealth { healthy: false, error: Some("stopped".into()) };
    let json = serde_json::to_string(&ev).unwrap();
    assert!(json.contains(r#""type":"service_health""#) && json.contains(r#""healthy":false"#));
}

#[test]
fn warp_summary_never_serializes_private_key() {
    let profile = WarpProfile {
        private_key: "SECRET_WARP_PRIVKEY".into(),
        peer_public_key: "pub".into(),
        address: "172.16.0.2/32".into(),
        dns: "1.1.1.1".into(),
        endpoint_ip: "162.159.192.1".into(),
        endpoint_port: 2408,
        mtu: 1280,
        account_id: "acc-1".into(),
        account_type: "free".into(),
        colo: Some("SIN".into()),
        country: Some("SG".into()),
        city: Some("Singapore".into()),
        latitude: Some(1.35),
        longitude: Some(103.82),
        ping_ms: Some(12.5),
    };
    let summary = WarpSummary::from(&profile);
    let json = serde_json::to_string(&summary).unwrap();
    assert!(!json.contains("SECRET_WARP_PRIVKEY"));
    assert_eq!(summary.display_brand, "Cloudflare WARP");
    assert!(!summary.is_warp_plus);
}

#[tokio::test]
async fn ndjson_loop_emits_error_on_malformed_line_and_continues() {
    let input = b"{not-json}\n{\"type\":\"refresh_status\"}\n";
    let mut out = Vec::new();
    run_ndjson_loop(&input[..], &mut out, |cmd| async move {
        assert!(matches!(cmd, BridgeCommand::RefreshStatus));
        vec![BridgeEvent::ServiceHealth { healthy: true, error: None }]
    }).await.unwrap();
    let lines: Vec<&str> = std::str::from_utf8(&out).unwrap().lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains(r#""type":"error""#));
    assert!(lines[1].contains(r#""type":"service_health""#));
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p freeton-bridge`
Expected: FAIL (missing modules/symbols).

- [ ] **Step 4: Implement `protocol.rs` and `run_ndjson_loop` in `main.rs`**

In `protocol.rs`:
- `#[serde(tag = "type", rename_all = "snake_case")] pub enum BridgeCommand` with variants `Init`, `SrpLogin { username, password, two_factor, pending_session_id: Option<String> }`, `Logout`, `ScanServers { fetch_location: bool }`, `Connect { server: ServerNode }`, `Disconnect`, `RefreshStatus`, `UpdateUiPrefs { ui_theme: Option<UiThemeMode>, animations_enabled: Option<bool> }`, `WarpRegister`, `WarpDelete`.
- `#[serde(tag = "type", rename_all = "snake_case")] pub enum BridgeEvent` with all 16 event variants from Spec §5.3 (`InitState`, `ServiceHealth`, `TunnelState`, `LoginStatus`, `LoginNeedsTwoFactor`, `LoginSuccess`, `LoginCaptchaRequired`, `LoginError`, `LoggedOut`, `ScanProgress`, `ScanComplete`, `ScanNeedsLogin`, `ScanError`, `PrefsUpdated`, `WarpUpdated`, `Error`).
- `WarpSummary` (`display_brand: String`, `is_warp_plus: bool`, `account_id: String`, `colo: Option<String>`, `country: Option<String>`, `city: Option<String>`, `ping_ms: Option<f64>`), `ServiceHealthPayload`, `TunnelStatePayload` (helper `from_health_state(&TunnelHealthState, Option<String>)`), `UserLocationPayload`, `NoticeLevelPayload`.
In `main.rs`:
- `pub async fn run_ndjson_loop<R, W, F, Fut>(reader: R, writer: W, handler: F) -> io::Result<()>` reading lines from `BufReader`, skipping blank lines, emitting `BridgeEvent::Error` on invalid JSON without exiting, and writing one JSON line + `\n` + flush per returned event.
- `main()` configures `tracing_subscriber` to `std::io::stderr` so `stdout` remains pure NDJSON.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml -p freeton-bridge`
Expected: PASS (3 tests passing).

- [ ] **Step 6: Commit**

```powershell
git add rust/Cargo.toml rust/freeton-bridge/
git commit -m "feat(bridge): scaffold freeton-bridge crate and NDJSON protocol"
```

---

### Task 2: `rust/freeton-bridge` Command Handlers & Named Pipe Client

**Files:**
- Create: `rust/freeton-bridge/src/pipe.rs`
- Create: `rust/freeton-bridge/src/handlers.rs`
- Modify: `rust/freeton-bridge/src/main.rs`

**Interfaces:**
- Consumes: Task 1 `protocol::*`; `freeton_core::{api::*, ping::ping_servers, storage::*, warp::*, wg::*}`.
- Produces: `PipeTransport` trait (`send_request(&self, req: &ServiceRequest) -> Result<ServiceResponse, String>`), `NamedPipeTransport` (connecting to `SERVICE_PIPE_NAME` `\\.\pipe\FreetonVPNService` with 5s status / 20s control timeout), `BridgeState`, `handle_command(state: &BridgeState, cmd: BridgeCommand, emit: &(dyn Fn(BridgeEvent) + Send + Sync))`.

- [ ] **Step 1: Write failing tests in `rust/freeton-bridge/src/handlers.rs`**

Cover every Review Focus item owned by `freeton-bridge`:
1. `logout_preserves_prefs_static_key_and_warp_while_disconnecting_proton_tunnel`:
   - Seed mock `CredentialStore` with `KEYRING_SERVICE_SRP` session, `ClientConfig { ui_theme: UiThemeMode::Purple, dns: "9.9.9.9", private_key: "dyn", expiration: 999999, .. }`, `WarpProfile`, and temp `servers_cache.json`.
   - Assert `logout` sends `ServiceRequest::Disconnect` when active tunnel is Proton, clears `KEYRING_SERVICE_SRP` + cache + `private_key`/`public_key`/`expiration`, keeps `ui_theme == Purple`, `dns == "9.9.9.9"`, and `WarpProfile`, and emits `LoggedOut { servers }` containing WARP.
   - Second assertion: when `expiration == 0` (static `.conf` key) and active tunnel is WARP (`is_warp_server`), `logout` does NOT send `Disconnect` and keeps `private_key` intact.
2. `scan_servers_runs_warp_only_when_logged_out_with_warp_profile`:
   - With no Proton session and a saved `WarpProfile`, call `ScanServers { fetch_location: false }` with injected probe stub and assert `ScanComplete` returns `[warp_node]` (never `ScanNeedsLogin`).
3. `update_ui_prefs_preserves_wireguard_and_network_fields`:
   - Seed `ClientConfig` with non-default `private_key`, `dns`, `port`, `allow_lan_access: true`, `excluded_ips: "100.64.0.0/10"`. Update only `ui_theme: Some(UiThemeMode::Oled)` and assert all non-UI fields are unchanged on disk/keyring.
4. `refresh_status_unreachable_pipe_emits_unhealthy_service_without_error`:
   - Inject failing `PipeTransport`, run `RefreshStatus`, assert `ServiceHealth { healthy: false, error: Some(_) }` and `TunnelState { status: "disconnected", .. }`.
5. `srp_login_human_verification_emits_login_captcha_required`:
   - Against local mock HTTP server returning Proton code `9001` (`NeedsHumanVerification`), assert `BridgeEvent::LoginCaptchaRequired` is emitted.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --manifest-path rust/Cargo.toml -p freeton-bridge`
Expected: FAIL (missing `pipe.rs` / `handlers.rs`).

- [ ] **Step 3: Implement `pipe.rs`, `handlers.rs`, and wire `main.rs`**

Key behaviors:
- `BridgeState` holds `store: Arc<dyn CredentialStore>`, `pipe: Arc<dyn PipeTransport>`, `cache_path: PathBuf`, `pending_2fa: Mutex<HashMap<String, StoredAuthSession>>`, `next_pending_id: AtomicU64`, `proton_client: ProtonClient`, and optional `warp_probe_override` for tests.
- `Init`: loads `ClientConfig`, `read_windows_accent_color()`, `read_windows_geo_country_code()`, `load_auth_session()` (extracting `account` only), `ServerCacheManager::load(&cache_path)`, `load_warp_profile()`, queries `ServiceRequest::Status` via `pipe` (degrading cleanly to `healthy: false` if unreachable), appends WARP `ServerNode` if `WarpProfile` exists and not already present, emits `InitState`.
- `SrpLogin`: if `pending_session_id` is provided, pops from `pending_2fa` and calls `submit_2fa`; else calls `login_srp`. On `Authenticated(sess)`, saves via `store.save_auth_session` and emits `LoginSuccess { account }`; on `NeedsTwoFactor(sess)`, stores `sess` in `pending_2fa` under an opaque ID and emits `LoginNeedsTwoFactor { account, pending_session_id }`; on `NeedsHumanVerification`, emits `LoginCaptchaRequired` explaining to sign in once via the `egui` Freeton VPN app.
- `Connect { server }`: if `is_warp_server(&server)` builds `ValidatedTunnelSpec` via `validate_and_build_warp_conf`; else calls `ensure_wg_key(false)` and `validate_and_build_conf`. Sends `ServiceRequest::Connect(spec)`, polls `ServiceRequest::Status` briefly (up to 20s or until `Connected`/`Unverified`/`Disconnected`) emitting `TunnelState` progress, and on `Connected` calls `fetch_public_ip()` and emits `TunnelState` with `live_public_ip`.
- `Disconnect`: sends `ServiceRequest::Disconnect` and emits updated `TunnelState`.
- `WarpRegister` / `WarpDelete`: delegates to `register_warp_profile` + `probe_warp_pop_and_ping` + `save_warp_profile`, or `delete_warp_profile`, emitting `WarpUpdated`.
- Wire `main.rs` so `stdin` commands dispatch via `tokio::spawn` and `mpsc::unbounded_channel::<BridgeEvent>` serializes all stdout writes cleanly without blocking the stdin reader.

- [ ] **Step 4: Run workspace tests to verify they pass**

Run: `cargo test --manifest-path rust/Cargo.toml --workspace`
Expected: PASS (all `freeton-core`, `freeton-service`, `freeton-app`, and `freeton-bridge` tests pass).

- [ ] **Step 5: Commit**

```powershell
git add rust/freeton-bridge/src/
git commit -m "feat(bridge): implement freeton-core command handlers and Named Pipe transport"
```

---

### Task 3: Flutter SDK Setup (`E:\flutter`), Project Scaffold & Material 3 Themes

**Files:**
- Install: `E:\flutter` (if `E:\flutter\bin\flutter.bat` does not already exist) + add `E:\flutter\bin` to User `PATH`
- Create: `flutter/` via `flutter create --platforms=windows --org com.freeton --project-name freeton_flutter flutter`
- Modify: `flutter/pubspec.yaml` (add `window_manager`, `flutter_test`, `assets/logo.png`)
- Create: `flutter/assets/logo.png` (copied from `website/assets/images/logo.png`)
- Create: `flutter/lib/theme/freeton_theme.dart`
- Create: `flutter/test/theme_test.dart`

**Interfaces:**
- Produces: `enum FreetonThemeMode { teal, purple, oled, system }`, `FreetonExtraColors extends ThemeExtension<FreetonExtraColors>`, `ThemeData buildFreetonTheme(FreetonThemeMode mode, {Color? windowsAccent, bool animationsEnabled = true})`.

- [ ] **Step 1: Ensure Flutter stable SDK is ready at `E:\flutter` and scaffold `flutter/`**

Check `Test-Path E:\flutter\bin\flutter.bat`. If missing, clone/extract official Flutter stable SDK to `E:\flutter` (requires `BypassSandbox: true` only for network clone/download + setting User PATH), run `flutter config --enable-windows-desktop`, and run `flutter doctor`. Verify `flutter create --platforms=windows --org com.freeton --project-name freeton_flutter flutter` succeeds, add `window_manager` in `flutter/pubspec.yaml` (`BypassSandbox: true` for `flutter pub get`), and copy `website/assets/images/logo.png` to `flutter/assets/logo.png`.

- [ ] **Step 2: Write failing tests in `flutter/test/theme_test.dart`**

```dart
void main() {
  test('teal, purple, and oled presets match exact spec surface & primary tokens', () {
    final teal = buildFreetonTheme(FreetonThemeMode.teal);
    expect(teal.useMaterial3, isTrue);
    expect(teal.splashFactory, equals(InkSparkle.splashFactory));
    expect(teal.colorScheme.surface, const Color(0xFF0E1513));
    expect(teal.colorScheme.primary, const Color(0xFF80D5C6));
    expect(teal.colorScheme.primaryContainer, const Color(0xFF005047));

    final purple = buildFreetonTheme(FreetonThemeMode.purple);
    expect(purple.colorScheme.surface, const Color(0xFF131218));
    expect(purple.colorScheme.primary, const Color(0xFFCFBCFF));

    final oled = buildFreetonTheme(FreetonThemeMode.oled);
    expect(oled.colorScheme.surface, const Color(0xFF000000));
  });

  test('system theme uses windowsAccent seed or falls back to teal when null', () {
    final fallback = buildFreetonTheme(FreetonThemeMode.system, windowsAccent: null);
    final teal = buildFreetonTheme(FreetonThemeMode.teal);
    expect(fallback.colorScheme.primary, teal.colorScheme.primary);

    final seeded = buildFreetonTheme(FreetonThemeMode.system, windowsAccent: const Color(0xFFE91E63));
    expect(seeded.colorScheme.primary, isNot(teal.colorScheme.primary));
  });

  test('animationsEnabled false clamps page transitions to zero duration', () {
    final noAnim = buildFreetonTheme(FreetonThemeMode.teal, animationsEnabled: false);
    final builder = noAnim.pageTransitionsTheme.builders[TargetPlatform.windows]!;
    expect(builder.runtimeType.toString(), contains('NoTransitions'));
  });
}
```

- [ ] **Step 3: Run test to verify it fails**

Run: `flutter test test/theme_test.dart` (in `E:\proton-node-checker\flutter`)
Expected: FAIL (`lib/theme/freeton_theme.dart` missing).

- [ ] **Step 4: Implement `flutter/lib/theme/freeton_theme.dart`**

Define `FreetonThemeMode` (`wireName` matching Rust `"teal" | "purple" | "oled" | "system"`), `FreetonExtraColors` (globe ocean/land/horizon/rim, `#F6821F` WARP orange, `#38BDF8` origin blue, metric green `#4ADE80` / yellow `#FBBF24` / red `#F87171`, `warningContainer`/`onWarningContainer`), and `buildFreetonTheme(...)` with exact spec hex colors + zero-duration `PageTransitionsBuilder` when `animationsEnabled == false`.

- [ ] **Step 5: Run test to verify it passes**

Run: `flutter test test/theme_test.dart`
Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add flutter/
git commit -m "feat(flutter): scaffold Windows Flutter project and Material 3 themes"
```

---

### Task 4: Dart Bridge Models, `ProcessBridgeClient` & `AppController`

**Files:**
- Create: `flutter/lib/bridge/models.dart`
- Create: `flutter/lib/bridge/bridge_client.dart`
- Create: `flutter/lib/state/app_controller.dart`
- Create: `flutter/test/bridge_client_test.dart`
- Create: `flutter/test/app_controller_test.dart`

**Interfaces:**
- Consumes: Task 1–2 NDJSON schema & `ServerNode` camelCase JSON (`entryCountry`, `entryIP`, `exitIP`, `x25519PublicKey`, `activePhysicalServers`, `pingTarget`, `pingMs`), Task 3 `FreetonThemeMode`.
- Produces: `ServerNode`, `UserLocation`, `WarpSummary`, `TunnelState`, `ServiceHealth`, `BridgeEvent`, `BridgeTransport` (abstract), `ProcessBridgeClient`, `AppController extends ChangeNotifier` (`connect`, `disconnect`, `selectAndConnect`, `refreshStatus`, `scanServers`, `login`, `logout`, `setThemeMode`, `setAnimationsEnabled`, `registerWarp`, `deleteWarp`, `sessionDuration`).

- [ ] **Step 1: Write failing tests in `flutter/test/bridge_client_test.dart` and `flutter/test/app_controller_test.dart`**

- `bridge_client_test.dart`:
  - `decodes chunked UTF-8 NDJSON frames split across byte chunks` (feed partial multi-byte Vietnamese UTF-8 line across two `Stream<List<int>>` chunks and verify parsed `BridgeEvent`).
  - `skips stray non-JSON stdout lines without crashing and surfaces exit event`.
  - `ServerNode.fromJson / toJson preserves camelCase keys expected by freeton-core`.
- `app_controller_test.dart`:
  - `initState restores logged-in Proton state or WARP-only state into Home`.
  - `2FA login flow stores pendingSessionId and completes on second submit`.
  - `setThemeMode updates currentTheme immediately and sends update_ui_prefs`.
  - `connected tunnel ticks sessionDuration every second`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `flutter test test/bridge_client_test.dart test/app_controller_test.dart`
Expected: FAIL.

- [ ] **Step 3: Implement `models.dart`, `bridge_client.dart`, and `app_controller.dart`**

- `ProcessBridgeClient`: resolves `freeton-bridge.exe` via `FREETON_BRIDGE_PATH` -> sibling to `Platform.resolvedExecutable` -> `../rust/target/debug/freeton-bridge.exe` -> `../rust/target/release/freeton-bridge.exe`; spawns with `ProcessStartMode.normal`; transforms stdout via `utf8.decoder` + `LineSplitter()`, catching `FormatException` on non-JSON lines; closes `stdin` and kills child cleanly on `dispose()`.
- `AppController`: injects `BridgeTransport` for deterministic testing, starts periodic 3.5s `refreshStatus` polling + 1s timer when `tunnelState.isVerified`, sorts/filters servers cleanly, and computes `canEnterHome => isLoggedIn || warp != null`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `flutter test test/bridge_client_test.dart test/app_controller_test.dart`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add flutter/lib/bridge/ flutter/lib/state/ flutter/test/bridge_client_test.dart flutter/test/app_controller_test.dart
git commit -m "feat(flutter): add NDJSON bridge client, models, and AppController"
```

---

### Task 5: Interactive 3D Orthographic Globe (`CustomPainter` + Physics + Markers)

**Files:**
- Create: `flutter/lib/globe/globe_data.dart`
- Create: `flutter/lib/globe/globe_math.dart`
- Create: `flutter/lib/globe/globe_widget.dart`
- Create: `flutter/test/globe_math_test.dart`

**Interfaces:**
- Consumes: `FreetonExtraColors` (Task 3), `ServerNode` & `UserLocation` (Task 4).
- Produces: `GlobeCountryMarker`, `projectOrthographic`, `projectMarkerToScreen`, `buildCountryMarkers`, `hitTestMarker`, `GlobeWidget({required servers, required userOrigin, required isConnecting, required tunnelRunning, required tunnelVerified, required animationsEnabled, selectedServer, connectedServer, onSelectCountry})`.

- [ ] **Step 1: Write failing tests in `flutter/test/globe_math_test.dart`**

```dart
test('projectOrthographic places front-hemisphere point with z > 0 and antipode with z < 0', () {
  final front = projectOrthographic(16.0, 102.0, yawRad: 102.0 * pi / 180, pitchRad: 16.0 * pi / 180);
  final back = projectOrthographic(-16.0, -78.0, yawRad: 102.0 * pi / 180, pitchRad: 16.0 * pi / 180);
  expect(front.z, greaterThan(0.9));
  expect(back.z, lessThan(-0.9));
});

test('buildCountryMarkers emits WARP marker offset +2.2 deg lon when overlapping Proton country', () {
  final markers = buildCountryMarkers([protonSgNode, warpSgNode]);
  final proton = markers.firstWhere((m) => !m.isWarp);
  final warp = markers.firstWhere((m) => m.isWarp);
  expect(warp.lon - proton.lon, closeTo(2.2, 0.01));
});

test('hitTestMarker picks closest front-facing marker within radius and ignores back markers', () {
  final markers = buildCountryMarkers([protonSgNode, protonUsNode]);
  final sgPos = projectMarkerToScreen(markers.firstWhere((m) => m.countryCode == 'SG'), size: const Size(300, 300), yawRad: 103.82 * pi / 180, pitchRad: 1.35 * pi / 180, zoom: 1.0);
  expect(hitTestMarker(markers, sgPos!, size: const Size(300, 300), yawRad: 103.82 * pi / 180, pitchRad: 1.35 * pi / 180, zoom: 1.0)?.countryCode, 'SG');
  expect(hitTestMarker(markers, const Offset(150, 150), size: const Size(300, 300), yawRad: -76.18 * pi / 180, pitchRad: -1.35 * pi / 180, zoom: 1.0), isNull);
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `flutter test test/globe_math_test.dart`
Expected: FAIL.

- [ ] **Step 3: Port `globe_data.dart` and implement `globe_math.dart` + `globe_widget.dart`**

Port the exact `land_dots` generation / polygon data and `FALLBACK_COUNTRY_COORDS` from `rust/freeton-app/src/ui/globe_data.rs`, and the orthographic projection, `buildCountryMarkers`, great-circle flight arc interpolation, inertia drag (`GestureDetector` pan/tap), auto-recenter, and landing pulse in `GlobeWidget` (using a `Ticker` only when `animationsEnabled == true`).

- [ ] **Step 4: Run test to verify it passes**

Run: `flutter test test/globe_math_test.dart`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add flutter/lib/globe/ flutter/test/globe_math_test.dart
git commit -m "feat(flutter): implement interactive 3D orthographic Globe widget"
```

---

### Task 6: Frameless `400×640` M3 App Shell, Home Screen & Status Card

**Files:**
- Create: `flutter/lib/ui/app_shell.dart`
- Create: `flutter/lib/ui/status_card.dart`
- Create: `flutter/lib/ui/home_screen.dart`
- Create: `flutter/test/home_screen_test.dart`
- Modify: `flutter/lib/main.dart`

**Interfaces:**
- Consumes: Tasks 3–5.
- Produces: `AppShell`, `StatusCard`, `HomeScreen`.

- [ ] **Step 1: Write failing widget tests in `flutter/test/home_screen_test.dart`**

- `renders all tunnel headlines ("CHƯA BẬT VPN", "ĐANG KẾT NỐI...", "ĐÃ KẾT NỐI", "VPN CHƯA XÁC MINH") and Switch triggers connect/disconnect`.
- `displays Service Unavailable warning card with "Thử kiểm tra lại" button calling refreshStatus()`.
- `selected server card displays node name/ping/load and opens server drawer on tap`.

- [ ] **Step 2: Run test to verify it fails**

Run: `flutter test test/home_screen_test.dart`
Expected: FAIL.

- [ ] **Step 3: Implement `status_card.dart`, `home_screen.dart`, `app_shell.dart`, and `main.dart`**

- `main.dart`: initializes `window_manager` (`Size(400, 640)`, `TitleBarStyle.hidden`, centered) and runs `FreetonApp` with `AnimatedTheme` / `MaterialApp`.
- `AppShell`: persistent `48px` `DragToMoveArea` titlebar (`logo.png`, `"Freeton VPN"`, `"by pishun"`, Refresh `IconButton`, Accounts `IconButton` with active dot, Settings `IconButton`, Minimize `IconButton`, Close `IconButton`) hosted around a nested `Navigator` so Login, Home, and Server Drawer all share the frameless bar.
- `StatusCard`: tonal `AnimatedContainer` (`borderRadius: 24`), status title + `HH:MM:SS` pill badge + exit IP/endpoint subtitle + genuine M3 `Switch`.
- `HomeScreen`: `StatusCard` + conditional `serviceHealth` warning card (`"Thử kiểm tra lại"`) + expanded `GlobeWidget` + bottom Selected Server `Card` (`InkWell` opening `ServerDrawerScreen`).

- [ ] **Step 4: Run test to verify it passes**

Run: `flutter test test/home_screen_test.dart`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add flutter/lib/main.dart flutter/lib/ui/app_shell.dart flutter/lib/ui/status_card.dart flutter/lib/ui/home_screen.dart flutter/test/home_screen_test.dart
git commit -m "feat(flutter): implement frameless M3 app shell and Home screen"
```

---

### Task 7: Server Drawer, Login/2FA View, Settings & Accounts Sheets

**Files:**
- Create: `flutter/lib/ui/server_drawer_screen.dart`
- Create: `flutter/lib/ui/login_screen.dart`
- Create: `flutter/lib/ui/settings_sheet.dart`
- Create: `flutter/lib/ui/accounts_sheet.dart`
- Create: `flutter/test/screens_test.dart`
- Modify: `flutter/lib/ui/app_shell.dart` (wire routes & modal bottom sheets)

**Interfaces:**
- Consumes: Tasks 3–6 (`AppController`, `FreetonThemeMode`, `FreetonExtraColors`).
- Produces: `ServerDrawerScreen`, `LoginScreen`, `SettingsSheet`, `AccountsSheet`.

- [ ] **Step 1: Write failing widget tests in `flutter/test/screens_test.dart`**

- `ServerDrawerScreen filters by search query, quick FilterChip, and sort mode, and tapping a row calls selectAndConnect`.
- `LoginScreen submits credentials, transitions to 2FA input on login_needs_two_factor, displays CAPTCHA guidance banner, and shows "Quay lại" when WARP is active`.
- `SettingsSheet switches all 4 theme presets live and toggles "Hiệu ứng chuyển động (Animations)"`.
- `AccountsSheet triggers Proton logout/login and Cloudflare WARP "Kích hoạt tự động" / "Xóa"`.

- [ ] **Step 2: Run test to verify it fails**

Run: `flutter test test/screens_test.dart`
Expected: FAIL.

- [ ] **Step 3: Implement the 4 views/sheets and wire into `app_shell.dart`**

Match exact Vietnamese labels from Spec §6.3:
- `ServerDrawerScreen`: Back arrow + `"Danh sách máy chủ"`, pill `SearchBar` (`"Tìm server, thành phố, quốc gia..."`), `FilterChip`s (`"Tất cả"`, `"Singapore"`, `"Nhật Bản"`, `"Hoa Kỳ"`, `"Hà Lan"`), sort menu (`"Tối ưu"`, `"Ping"`, `"Tải"`, `"A-Z"`), `ListView.builder` with semantic ping/load badges and WARP highlight.
- `LoginScreen`: brand card + Credential Manager note + email/password `TextField`s (obscure toggle) + conditional 2FA input + `FilledButton` (`"Đăng nhập"`) + inline error/CAPTCHA fallback card + conditional `"Quay lại"` button.
- `SettingsSheet`: `showModalBottomSheet` with 4 theme `ChoiceChip`s (`"Xanh ngọc"`, `"Tím"`, `"OLED"`, `"Windows"`) + `SwitchListTile` (`"Hiệu ứng chuyển động (Animations)"`).
- `AccountsSheet`: `showModalBottomSheet` with **Proton VPN** card and **Cloudflare WARP** card.

- [ ] **Step 4: Run test to verify it passes**

Run: `flutter test test/screens_test.dart`
Expected: PASS.

- [ ] **Step 5: Commit**

```powershell
git add flutter/lib/ui/ flutter/test/screens_test.dart
git commit -m "feat(flutter): add Server Drawer, Login/2FA, Settings, and Accounts UI"
```

---

### Task 8: Release Build Script, Full Verification & Footprint Benchmark

**Files:**
- Create: `flutter/scripts/build_windows_prototype.ps1`

- [ ] **Step 1: Write `flutter/scripts/build_windows_prototype.ps1`**

Runs `cargo build --manifest-path rust/Cargo.toml --release -p freeton-bridge`, runs `flutter build windows --release` in `flutter/`, copies `rust/target/release/freeton-bridge.exe` next to `flutter/build/windows/x64/runner/Release/freeton_flutter.exe`, and prints total Release directory size (MB).

- [ ] **Step 2: Run all Rust and Flutter tests**

Run:
- `cargo test --manifest-path rust/Cargo.toml --workspace`
- `flutter test` (inside `flutter/`)
Expected: 100% PASS with zero skipped or failing tests.

- [ ] **Step 3: Execute release build script & capture footprint metrics**

Run: `powershell -NoProfile -ExecutionPolicy Bypass -File .\flutter\scripts\build_windows_prototype.ps1`
Verify `freeton_flutter.exe` and `freeton-bridge.exe` exist in `flutter/build/windows/x64/runner/Release/`. Launch the release binary briefly to verify it starts cleanly, opens `400×640` M3 UI, talks to `freeton-bridge.exe`, and log idle RAM + bundle size alongside `rust/target/release/FreetonVPN.exe` (if built) for Spec §8 evaluation.

- [ ] **Step 4: Commit**

```powershell
git add flutter/scripts/build_windows_prototype.ps1
git commit -m "build(flutter): add Windows prototype release bundle script"
```
