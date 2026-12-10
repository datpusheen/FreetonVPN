# Settings Auto-Close & WARP Auto-Retry — Design (short)

**Branch:** `exp/flutter-m3` · **Date:** 2026-12-10

## Intent
Fix two UX pain points reported on the Flutter prototype:
1. Tapping **Lưu & Áp dụng** in Settings stays inside the Settings screen instead of returning to the main globe screen once saved cleanly.
2. Connecting to Cloudflare WARP occasionally sits on **ĐANG KẾT NỐI...** for the full 20s service timeout without completing a WireGuard handshake until manually toggled off and back on.

## Goals
1. **Settings auto-close on clean save:** Tapping **Lưu & Áp dụng** closes `SettingsScreen` back to the globe screen once `SettingsSavedEvent` finishes with no error and no warning, shows a brief floating `SnackBar`, and clears `settingsNotice` so reopening Settings starts clean. Validation errors (`BridgeErrorEvent` with `command == 'save_settings'`) or save warnings keep Settings open with the banner visible. Clicking the **DEV MODE** pill or the secret dev tap does not auto-close.
2. **WARP early-timeout auto-retry in `freeton-bridge`:** Only when connecting to a WARP server (`is_warp_server(&server)`), attempt up to **4 tries**, each waiting up to **6 seconds** for handshake + DNS verification. If an attempt times out (either early 6s bridge deadline or service `HANDSHAKE_TIMEOUT`), cancel the stuck connect via `ServiceRequest::Disconnect`, wait **300 ms**, and retry automatically. Rotate WARP ports across attempts: attempts 1–2 use the profile's configured port (default `2408`) to grab a fresh UDP socket/NAT mapping; attempt 3 tries `500` (or `2408` if base was `500`); attempt 4 tries `4500` (or `2408` if base was `4500`). Before retries 2..4, emit `TunnelState(Connecting, reason: "Đang thử lại WARP (lần {n}/4 • cổng {port})...")`. Stop immediately on non-retryable errors (`PipeError::Unavailable`, `INVALID_SPEC`, `INSTALL_FAILED`) or user cancellation (`Disconnect`, a newer `Connect`, or `ShutdownOnExit`). After all 4 attempts fail, emit an error and `Disconnected`.
3. **Cancelable connecting UI:** `StatusCard` shows `tunnel.reason` while `tunnel.isConnecting` (falling back to `$srvName • $ip`) and keeps the `Switch` / card tap enabled during `connecting` (only disabling during `disconnecting`), so `AppController.toggleVpn()` cancels an in-flight connect or retry loop immediately.

## Non-goals / Anti-goals
- Do not modify `rust/freeton-core`, `rust/freeton-service`, or `rust/freeton-app`.
- Do not add new Cargo or pub dependencies or change the bridge JSON schema (`TunnelStatePayload.reason` already exists).
- Proton VPN nodes keep the existing single-attempt connect flow.
- Do not intercept `Unverified` after a connection has already succeeded (Approach 1 only).

## Approaches Considered
- **Chosen — Bridge-side WARP retry + Flutter UI cancel & save-pop:** Uses existing `ServiceRequest::Disconnect` cancellation in `freeton-service`, supports port rotation (`2408` / `500` / `4500`), avoids Dart/Rust async races, and keeps running even when minimized to system tray.
- **Rejected — Dart-side timer in `AppController`:** Prone to stale response races between overlapping `Connect`/`Disconnect` commands and cannot rotate WARP ports cleanly.
- **Rejected — Modifying `freeton-service` timeouts:** Requires changing the Windows Service crate and elevating via UAC to reinstall the service.

## Left to the Builder
Exact cancel-token coordination in `BridgeState`, unit/widget test scaffolding for timed retries and Settings pop behavior.
