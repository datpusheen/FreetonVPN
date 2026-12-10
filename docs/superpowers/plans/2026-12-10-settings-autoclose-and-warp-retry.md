# Settings Auto-Close & WARP Auto-Retry Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (default inline execution) or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Auto-close Settings back to Home on a clean **Lưu & Áp dụng**, and add a cancelable 4-attempt (6s/attempt, port-rotating) auto-retry loop for WARP connections with live retry status and cancelable Switch UI.

**Architecture:** `rust/freeton-bridge` owns the WARP retry/cancel loop and emits existing `TunnelState(Connecting, reason: ...)` updates; `AppController`, `StatusCard`, and `SettingsScreen` surface retry progress, allow cancelling via `toggleVpn()`, and pop Settings on clean save.

**Tech Stack:** Rust (`tokio`, `freeton-bridge`), Flutter/Dart (`E:\flutter\bin\flutter.bat`).

**Spec:** `docs/superpowers/specs/2026-12-10-settings-autoclose-and-warp-retry-design.md`

## Global Constraints
- Stay on branch `exp/flutter-m3`; never modify `rust/freeton-core`, `rust/freeton-service`, or `rust/freeton-app`.
- No new Cargo or pub dependencies; keep wire JSON schema compatible (`TunnelStatePayload.reason` already exists).
- Proton VPN servers stay single-attempt; retry loop applies only when `is_warp_server(&server)` is true.
- Run `cargo test --offline --manifest-path E:\proton-node-checker\rust\Cargo.toml -p freeton-bridge` for Rust checks and `E:\flutter\bin\flutter.bat test --no-pub` / `analyze --no-pub --no-fatal-infos` outside the sandbox (`BypassSandbox: true`).

## Review Focus
1. User taps Switch/Disconnect while WARP is mid-attempt or sleeping between retries: loop exits cleanly via cancellation without emitting an error or launching another `Connect`.
2. Service pipe unavailable (`PipeError::Unavailable`) during WARP connect: fails immediately on attempt 1 without waiting/retrying 4 times.
3. Settings validation error (`BridgeErrorEvent` with `command: 'save_settings'`) or `SettingsSavedEvent(warning: non-null)`: Settings stays open and shows the notice banner inside Settings.
4. Clicking the `DEV MODE` badge in Settings saves without auto-closing Settings.
5. Profile configured with custom port `500` or `4500`: `warp_retry_ports(base)` starts with `base` twice and rotates through distinct fallbacks `[500, 500, 2408, 4500]` / `[4500, 4500, 2408, 500]`.

---

### Task 1: WARP early-timeout auto-retry & cancellation in `freeton-bridge`

**Files:**
- Modify: `rust/freeton-bridge/src/handlers.rs:45-130,273-284,923-1075,1076-1110` (plus `ShutdownOnExit` and `#[cfg(test)]` tests)

**Interfaces:**
- Produces:
  - `BridgeState` fields: `connect_generation: AtomicU64`, `connect_cancel: StdMutex<Option<(u64, watch::Sender<bool>)>>`, `warp_attempt_timeout: Duration` (`6s` prod), `warp_retry_delay: Duration` (`300ms` prod), plus test helper `BridgeState::for_test_with_timings(..., Duration, Duration)` if helpful.
  - `fn warp_retry_ports(base_port: u16) -> [u16; 4]` (default `2408` -> `[2408, 2408, 500, 4500]`; `500` -> `[500, 500, 2408, 4500]`; `4500` -> `[4500, 4500, 2408, 500]`; other `p` -> `[p, p, 2408, 4500]`).
  - `TunnelStatePayload { status: TunnelStatusKind::Connecting, active_tunnel: None, reason: Some("Đang thử lại WARP (lần {n}/4 • cổng {port})..."), live_public_ip: None }` emitted before retries 2..4.

- [ ] **Step 1: Write failing unit tests in `rust/freeton-bridge/src/handlers.rs`**
  - `warp_retry_ports_rotates_around_base_port`: asserts schedules for `2408`, `500`, `4500`, `1701`.
  - `warp_connect_retries_on_early_timeout_and_succeeds`: slow/hanging first `Connect` response past short test `warp_attempt_timeout` (`40ms`) triggers `ServiceRequest::Disconnect`, sleeps `warp_retry_delay`, emits `Connecting` with `reason` `"Đang thử lại WARP (lần 2/4"`, and succeeds on attempt 2 (`TunnelStatusKind::Connected`).
  - `warp_connect_exhausts_four_attempts_and_rotates_ports`: all 4 attempts time out -> verifies 4 `Connect` requests using expected port schedule `[2408, 2408, 500, 4500]` and final `Error` + `Disconnected`.
  - `warp_connect_cancelled_by_disconnect_stops_retry_cleanly`: while attempt 1 is pending/sleeping, `BridgeCommand::Disconnect` cancels the retry loop so no further `Connect` is sent and no `BridgeEvent::Error` is emitted.
  - `warp_connect_fails_fast_when_service_unavailable`: `PipeError::Unavailable` stops on attempt 1 (only 1 `Connect` sent).
- [ ] **Step 2: Run tests to verify RED**
  - Run: `cargo test --offline --manifest-path E:\proton-node-checker\rust\Cargo.toml -p freeton-bridge warp_retry` -> Expected: FAIL (missing symbols/behavior).
- [ ] **Step 3: Implement cancellation token, `warp_retry_ports`, and WARP retry loop in `handlers.rs`**
  - Register a fresh `(gen, cancel_tx)` on `handle_connect` start (cancelling any prior connect); clear it when finished if still matching `gen`; cancel active connect in `handle_disconnect` and `ShutdownOnExit`.
  - Wait on `state.pipe.send_request(&ServiceRequest::Connect(spec), PIPE_CONNECT_TIMEOUT)` inside `tokio::select!` against both `cancel_rx` and `tokio::time::sleep(attempt_timeout)` for WARP. On timeout, send `ServiceRequest::Disconnect` (`PIPE_CONTROL_TIMEOUT`), sleep `warp_retry_delay` cancelably, then continue loop with next port (`wp.endpoint_port = port`). If cancelled, return quietly (letting `handle_disconnect` or the newer connect own the state). Only non-retryable errors (`PipeError::Unavailable`, spec validation errors, `INSTALL_FAILED`, `INVALID_SPEC`, `CONF_WRITE_FAILED`) break immediately.
- [ ] **Step 4: Run Rust tests**
  - Run: `cargo test --offline --manifest-path E:\proton-node-checker\rust\Cargo.toml -p freeton-bridge` -> Expected: all pass.
- [ ] **Step 5: Commit**
  - `git add rust/freeton-bridge/src/handlers.rs`
  - `git commit -m "bridge: auto-retry WARP connect on handshake timeout with port rotation"`

---

### Task 2: Cancelable connecting state & `save_settings` error surface in Flutter

**Files:**
- Modify: `flutter/lib/state/app_controller.dart:330-340,409-426,644-658`
- Modify: `flutter/lib/ui/status_card.dart:39-48,97`
- Test: `flutter/test/app_controller_test.dart`, `flutter/test/home_screen_test.dart`

**Interfaces:**
- Consumes: `TunnelState(status: TunnelStatus.connecting, reason: ...)` from Task 1.
- Produces:
  - `AppController.toggleVpn()` sends `disconnect()` when `tunnelState.isRunning || tunnelState.isConnecting` (only ignores `isDisconnecting`).
  - `AppController.clearSettingsNotice()` clears `settingsNotice` & `settingsNoticeIsError`.
  - `BridgeErrorEvent(command: 'save_settings')` in `AppController` sets `settingsNotice = event.message; settingsNoticeIsError = true;` as well as resetting `settingsSaving = false`.
  - `StatusCard` shows `tunnel.reason` when non-empty in `isConnecting`, and sets `switchBusy = tunnel.isDisconnecting` so Switch and card tap remain active to cancel connecting/retrying.

- [ ] **Step 1: Inspect `flutter/test/app_controller_test.dart` around tunnel/settings tests and add failing tests**
  - In `app_controller_test.dart`:
    - `toggleVpn sends disconnect when tunnel is connecting`: set `Connecting`, call `toggleVpn()`, expect `disconnect` sent.
    - `save_settings BridgeErrorEvent sets settingsNotice and settingsNoticeIsError`: emit `BridgeErrorEvent(command: 'save_settings', message: 'Port lỗi')`, expect `settingsSaving == false`, `settingsNoticeIsError == true`, `settingsNotice == 'Port lỗi'`.
  - In `home_screen_test.dart`:
    - `StatusCard shows connecting reason and allows cancelling via Switch`: emit `TunnelState(status: TunnelStatus.connecting, reason: 'Đang thử lại WARP (lần 2/4 • cổng 500)...')`, assert reason text rendered and tapping `Switch` sends `disconnect`.
- [ ] **Step 2: Run targeted Flutter tests to verify RED**
  - Run: `E:\flutter\bin\flutter.bat test --no-pub test/app_controller_test.dart test/home_screen_test.dart` -> Expected: FAIL.
- [ ] **Step 3: Implement changes in `app_controller.dart` and `status_card.dart`**
- [ ] **Step 4: Re-run tests to verify GREEN**
  - Run: `E:\flutter\bin\flutter.bat test --no-pub` -> Expected: all pass.
- [ ] **Step 5: Commit**
  - `git add flutter/lib/state/app_controller.dart flutter/lib/ui/status_card.dart flutter/test/app_controller_test.dart flutter/test/home_screen_test.dart`
  - `git commit -m "flutter: allow cancelling connecting state and surface WARP retry status"`

---

### Task 3: Settings auto-close back to globe on clean save

**Files:**
- Modify: `flutter/lib/ui/settings_sheet.dart:27-82,117-132,181-190`
- Test: `flutter/test/screens_test.dart`

**Interfaces:**
- Consumes: `AppController.settingsSaving`, `AppController.settingsNoticeIsError`, `AppController.settingsNotice`, `AppController.clearSettingsNotice()` from Task 2.
- Produces: `_SettingsScreenState._closeAfterSave` (true only while an explicit **Lưu & Áp dụng** tap is in flight; cleared & pops via `Navigator.maybePop(context)` + shows floating `SnackBar('Đã lưu & áp dụng cài đặt!')` when `!ctrl.settingsSaving && !ctrl.settingsNoticeIsError`, or resets `_closeAfterSave = false` on error/warning).

- [ ] **Step 1: Add failing widget tests in `flutter/test/screens_test.dart`**
  - `SettingsSheet closes back to home with snackbar when Lưu & Áp dụng succeeds`: push `SettingsScreen` onto a `Navigator` from a Home stub; tap `Lưu & Áp dụng`, emit `SettingsSavedEvent(...)`, pump, assert `SettingsScreen` is popped (`findsNothing`), `SnackBar` message shown, and `ctrl.settingsNotice` cleared.
  - `SettingsSheet stays open when save_settings fails or returns a warning`: verify Settings remains mounted and shows error/warning on both `BridgeErrorEvent(command: 'save_settings', ...)` and `SettingsSavedEvent(warning: '...')`.
  - `SettingsSheet DEV MODE toggle saves without closing`: tap `DEV MODE`, emit `SettingsSavedEvent`, assert `SettingsScreen` remains mounted.
- [ ] **Step 2: Run targeted tests to verify RED**
  - Run: `E:\flutter\bin\flutter.bat test --no-pub test/screens_test.dart --plain-name "SettingsSheet"` -> Expected: FAIL.
- [ ] **Step 3: Implement `_closeAfterSave` handling in `settings_sheet.dart`**
  - Capture `ScaffoldMessenger.maybeOf(context)` before popping so the floating `SnackBar` displays cleanly on the underlying `Scaffold` after `Navigator.pop(context)`.
  - Ensure both bottom-sheet and pushed-route `SettingsScreen` work (`Navigator.canPop(context)`).
- [ ] **Step 4: Run full Flutter test suite**
  - Run: `E:\flutter\bin\flutter.bat test --no-pub` -> Expected: all pass.
- [ ] **Step 5: Commit**
  - `git add flutter/lib/ui/settings_sheet.dart flutter/test/screens_test.dart`
  - `git commit -m "flutter: close Settings to globe after clean Save & Apply"`

---

### Task 4: Whole-branch verification, review & Release bundle

- [ ] **Step 1:** Commit spec + plan: `git add docs/superpowers/... && git commit -m "docs: settings autoclose and warp retry spec and plan"` (can be committed before or after implementation).
- [ ] **Step 2:** Run `cargo test --offline --manifest-path E:\proton-node-checker\rust\Cargo.toml -p freeton-bridge`, `E:\flutter\bin\flutter.bat analyze --no-pub --no-fatal-infos`, and `E:\flutter\bin\flutter.bat test --no-pub`.
- [ ] **Step 3:** Dispatch fresh `research` subagent (`Model: pro`) to review full diff against spec, Review Focus 1–5, and invariants; fix any Critical/Important issues via TDD.
- [ ] **Step 4:** Rebuild Release bundle via `powershell -ExecutionPolicy Bypass -File E:\proton-node-checker\flutter\scripts\build_windows_prototype.ps1` (outside sandbox). If `Release\freeton-bridge.exe` is locked by the user's running app, inform the user to quit from the system tray so the new bridge binary can be copied cleanly.
