# User Accounts Menu & Cloudflare WARP Support — Design Spec

Status: Approved
Date: 2026-12-07

## 1. Goal & Scope
Replace the wide email pill in the top bar with a compact user icon (`M3Icon::User`) that opens a dedicated **Tài khoản & Nguồn VPN** dialog (`ActiveDialog::Accounts`) managing both **Proton VPN** and **Cloudflare WARP** (native 1-click registration + `.conf` import). Once activated, Cloudflare WARP behaves as a first-class WireGuard node in the server list, on the 3D Globe (positioned via live PoP detection with a dedicated orange marker), in full-machine WireGuardNT connections (`MTU = 1280`), and in Game Mode head-to-head benchmarks.

## 2. Architecture Decisions
- **Approach A (Selected): Native 1-Click WARP Registration + `.conf` Import Fallback**
  - `freeton-core::warp` generates an ephemeral X25519 keypair, posts to `https://api.cloudflareclient.com/v0a2158/reg` (same flow as `wgcf`), normalizes the peer/interface fields, and stores the profile in Windows Credential Manager (`KEYRING_SERVICE_WG` / `warp_profile`).
  - Users with an existing `wgcf-profile.conf` (including WARP+ or Zero Trust profiles) can import it directly via `parse_warp_conf` (`[Interface]` + `[Peer]`).
- **MTU Support on `ValidatedTunnelSpec`:**
  - Add `#[serde(default = "default_wg_mtu")] pub mtu: u16` (validated `1200..=1500`, default `1380` for Proton, `1280` for WARP via `validate_and_build_warp_conf`) so existing Named Pipe IPC stays backwards-compatible while supporting WARP's lower MTU.
- **PoP Detection & 3D Globe Placement:**
  - `probe_warp_pop_and_ping` probes `http://www.cloudflare.com/cdn-cgi/trace` through a temporary `boringtun` WireGuard tunnel to `www.cloudflare.com:80` (falling back to direct HTTP trace if needed), extracts the 3-letter IATA `colo=` (e.g., `HKG`, `SIN`, `SGN`, `NRT`), and maps it to `(country, city, lat, lon)` via `lookup_cloudflare_colo`.
  - `build_country_markers` emits WARP as a standalone `GlobeCountryMarker` (`is_warp: true`, colored `C_WARP_ORANGE` `#F6821F`) and offsets longitude slightly (`+2.2°`) when near a Proton marker so it never hides behind Proton dots.
- **Game Mode Integration:**
  - `select_game_probe_candidates` guarantees the active WARP node is included alongside Proton candidates when enabled, and `run_game_benchmark` uses `warp_profile` credentials when probing a WARP server.
- **UI Flow:**
  - `render_top_bar` displays `M3Icon::User` (`30×30`) with a subtle status dot when Proton or WARP is active.
  - `ActiveDialog::Accounts` presents two cards (**Proton VPN** and **Cloudflare WARP**) with instant actions (`Đăng nhập`/`Đăng xuất`, `Kích hoạt tự động`/`Tạo khóa mới`, `Nhập .conf`, `Xóa`).
