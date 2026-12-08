# Game Mode: Optimal Node Ping Benchmark (Valorant v1) Design

**Date:** 2026-12-06  
**Branch:** `master`  
**Status:** Approved  
**Target Crates:** `freeton-core` (`Cargo.toml`, `src/lib.rs`, new `src/game_mode.rs`), `freeton-app` (`src/state.rs`, `src/ui/mod.rs`, `src/ui/m3.rs`, new `src/ui/game_mode.rs`)

---

## 1. Intent & Why

Currently, Freeton VPN ranks Proton Free nodes by ICMP ping from the user's PC to the VPN entry IP plus server load (`score_server`). For online games like **Valorant**, a low ping to a VPN node does not guarantee a low ping to the **game server**: depending on ISP international routing and peering with Riot Direct / AWS, turning on a VPN node in Singapore or Tokyo can either shave off significant latency or make ping worse than playing directly without VPN.

Inspired by **Mudfish VPN**'s route-ping comparison, **Game Mode** lets the user click a gamepad icon on the front screen, pick a game and regional game server (starting with Valorant), and benchmark real end-to-end RTT both **Direct (VPN OFF)** and **through candidate Proton Free nodes** — showing a clear comparison and letting the user connect full-machine VPN to the winning node in one click (or advising them to keep VPN OFF if Direct is already faster).

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **Front-Screen Access (`ui/mod.rs`, `ui/m3.rs`):** Add a `30×30` `M3Icon::Gamepad` button in the Top Bar right beside `Refresh`, reducing the account chip max width from `146.0` to `116.0` so all top-bar controls stay comfortably inside the `362px` inner width of the `390×610` window.
- **Extensible Game & Server Catalog (`GAME_CATALOG`):** Ship v1 with **Valorant** across **13 empirically verified AWS regional datacenter endpoints** (port `80`, HTTP/1.1 `HEAD /` Keep-Alive, verified to track real Valorant GamePod RTT within `±2–6 ms` without touching Valorant or Vanguard):
  - **Châu Á (AP/KR — default group):** Hong Kong (`dynamodb.ap-east-1.amazonaws.com:80`, default selected), Singapore (`dynamodb.ap-southeast-1.amazonaws.com:80`), Tokyo (`dynamodb.ap-northeast-1.amazonaws.com:80`), Mumbai (`dynamodb.ap-south-1.amazonaws.com:80`), Sydney (`dynamodb.ap-southeast-2.amazonaws.com:80`), Seoul (`dynamodb.ap-northeast-2.amazonaws.com:80`).
  - **Châu Âu (EU):** Frankfurt (`dynamodb.eu-central-1.amazonaws.com:80`), London (`dynamodb.eu-west-2.amazonaws.com:80`), Paris (`dynamodb.eu-west-3.amazonaws.com:80`), Stockholm (`dynamodb.eu-north-1.amazonaws.com:80`).
  - **Châu Mỹ (NA/SA):** US West — Oregon (`dynamodb.us-west-2.amazonaws.com:80`), US East — Virginia (`dynamodb.us-east-1.amazonaws.com:80`), São Paulo (`dynamodb.sa-east-1.amazonaws.com:80`).
  - *Note on Manila (`aws-mnl1`):* Omitted in v1 because Manila runs on an AWS Local Zone without a public DynamoDB endpoint (and candidate Manila speedtest hosts timed out); can be added in a follow-up once a reliable Manila probe endpoint is verified.
- **Smart Candidate Selection (`select_game_probe_candidates`):** Filter usable Proton Free WireGuard nodes (non-empty `entry_ip` and `x25519_public_key`) sorted by `score_server`; first select the best node per distinct country (up to 6 countries), then fill up to `max_candidates = 10` allowing at most 2 distinct-`entry_ip` nodes per `(country, city)` prioritizing lowest-scored cities so nearby Asian clusters (e.g., `SG`, `JP`) get multiple distinct-IP candidates while total scan duration stays ~8–12s.
- **Zero-Disruption Userspace WireGuard Probing (`boringtun = "0.7"`):** Measure end-to-end RTT in-process inside `FreetonVPN.exe` using ephemeral UDP sockets and the user's stored WireGuard `ClientConfig`, never touching Windows network adapters, routing tables, or `FreetonVPNService` during the scan.
- **SYN-Proxy-Proof End-to-End Keep-Alive Measurement:** Empirically proven during the spike — Proton VPN Accelerator (`TTL=64`) terminates bare TCP `SYN-ACK` locally on exit nodes (`SG`, `JP`, `CA`, `US`), making bare `SYN-ACK` RTT equal only `local → Proton`! Therefore, both Direct and Proton probes MUST open one TCP connection to `<target_host>:80`, send **4 sequential `HEAD / HTTP/1.1` (`Connection: keep-alive`) requests**, discard request `#0` (warm-up / backend connect), and compute **median RTT (ms)** and **jitter (`max - min` ms)** from requests `#1..#3`, then send a clean TCP `RST`.
- **Reliable Sequential Execution & Live Progress:** Probe candidates **sequentially (1 tunnel at a time)** to avoid concurrent same-key handshake/traffic contention observed in the 4-way concurrent spike run, with **1 automatic retry** (fresh ephemeral UDP socket + local index) if a node fails/times out, streaming live per-node progress to the UI with instant cancellation (`watch::Sender<bool>` + scan generation counter).
- **Clear VPN ON vs OFF Comparison & 1-Click Full-Machine Connect:** Display Direct baseline vs every probed Proton node (country, node name, RTT, delta vs Direct, jitter), highlight the winner, recommend VPN only when `best_vpn_ms + 2.0 <= direct_ms` (or Direct failed while VPN succeeded), and connect full-machine VPN via existing `state.select_and_connect_server(server)` (preserving user's LAN bypass / excluded IPs).
- **Safe Auth, Key, and Active-Tunnel Guards:**
  - Unauthenticated (`!is_logged_in`) → redirect to `AppView::Login`.
  - Empty server cache (`all_free_servers.is_empty()`) → inline empty state with button to run `state.start_scan()`.
  - Missing/expiring WireGuard key (`!client_config.has_usable_key(WG_KEY_REFRESH_WINDOW_SECS)`) → automatically call `deps.proton.ensure_wg_key(false)` inside the background worker before probing (handling `SessionExpired` identically to `EnsureWgKey` / `Connect`).
  - Active VPN (`tunnel_running || is_connecting_vpn`) → refuse silent double-tunneling; show an inline warning card with **"Ngắt VPN & Bắt đầu đo"** (`game_mode_pending_scan_after_disconnect` auto-starts the scan upon `WorkerEvent::DisconnectSucceeded`).

### Non-Goals
- Per-process or IP-range split tunneling for Valorant traffic (v1 connects full-machine WireGuard via `FreetonVPNService`).
- Reading, hooking, injecting, or modifying any Valorant / Riot Client / Vanguard files or processes.
- Modifying `freeton-service`, `tunnel.dll` / `wireguard.dll`, or Named Pipe IPC (`ServiceRequest` / `ServiceResponse`).
- Adding games other than Valorant in v1 (though `GAME_CATALOG` is data-driven for future expansion).

### Anti-Goals
- Reporting bare TCP `SYN-ACK` RTT through Proton as game ping (misleads users whenever Proton VPN Accelerator is active).
- Silently running Direct or `boringtun` probes through an already-active system VPN tunnel.
- Logging or exposing the user's WireGuard `private_key`.
- Blocking the `egui` UI thread or clipping/overflowing the fixed `390×610` window.

---

## 3. Constraints

- **Fixed Window & Layout (`ui/mod.rs`):** `390.0 × 610.0` logical pixels (`362 × 586` inside `CentralPanel` margins). `GameMode` renders cleanly under `wgpu` DX12, VM WARP software DX12, `glow` OpenGL fallback, and headless `egui::Context::run_ui` tests.
- **New Dependency:** Add `boringtun = "0.7"` to `rust/freeton-core/Cargo.toml` (already verified in spike to compile cleanly on `x86_64-pc-windows-msvc` and interoperate with Proton Free WireGuard peers). Reuse existing `base64`, `rand`, `tokio`, `tracing`, and `thiserror`.
- **Single-Tunnel Probe Discipline:** Only one `boringtun` probe runs at a time, bound to `0.0.0.0:0`, using a fresh random `local_index` (`u32 & 0x00FF_FFFF`), and must strictly enforce RFC-compliant IPv4 header checksums + TCP pseudo-header checksums and `ip_total_len - ihl - tcp_hlen` payload length parsing.
- **Lifetime & Cancellation Safety:** Active Game Mode scans must abort immediately on user cancel, logout (`request_logout` / `SessionExpired`), app shutdown (`closing`), or initiating a VPN connection (`connect_to_server`). Stale `WorkerEvent`s from superseded scan generations or auth generations must be ignored.
- **No Unapproved UI/Service Side Effects:** Probing never mutates `state.selected_server`, `state.all_free_servers`, or Windows network interfaces; only clicking **Connect** (on a node row or CTA) triggers `select_and_connect_server`.

---

## 4. Approaches Considered

### Approach A (Selected): In-Process Userspace WireGuard (`boringtun 0.7`) + HTTP/1.1 Keep-Alive Port 80
- **How it works:** `freeton-core::game_mode` resolves the selected game server hostname once, measures Direct HTTP/1.1 Keep-Alive RTT (`HEAD /`, 4 requests, median of `#1..#3`), then sequentially handshakes with each filtered Proton candidate over UDP using `boringtun::noise::Tunn` and runs the identical 4-request HTTP/1.1 Keep-Alive probe over crafted IPv4/TCP packets inside the WireGuard tunnel.
- **Pros:** Fast (~8–12s for 6–10 candidates × 1 target), zero disruption to Discord/browser/system networking, no UAC or service changes, defeated Proton's `TTL=64` SYN-proxy in live spike testing (`Direct HK = 31.0 ms`, `SG-FREE#32 → SG = 55.7 ms`, `SG-FREE#32 → HK = 85.7 ms`, `CA-FREE#36 → HK = 351.8 ms`).
- **Cons:** Requires `boringtun` crate and custom minimal IPv4/TCP packet framing + checksums in `freeton-core`, plus 1 retry / tuned timeouts for occasional cold node stalls.

### Approach B (Rejected): Sequential `FreetonVPNService` Tunnel Switching
- **How it works:** Repeatedly call `Connect` / `Disconnect` over Named Pipe using `wireguard.dll` for each candidate node, then run `TcpStream` probes through the system adapter.
- **Why rejected:** ~5–7s per Windows service install/handshake/DNS verify cycle (~30–60s total), disrupts all host applications/calls during measurement, and thrashes Windows network adapters.

### Approach C (Ruled Out): Mudfish-Style Server-Side Relay Agents
- **How it works:** Measure `node → game_server` from agents running on each VPN server and add `user → node`.
- **Why ruled out:** Proton AG owns the Proton Free servers; Freeton cannot deploy probe agents onto Proton infrastructure.

---

## 5. Detailed Design

### 5.1 `freeton-core::game_mode` (`rust/freeton-core/src/game_mode.rs`)

**Cargo & Exports:**
- Add `boringtun = "0.7"` to `rust/freeton-core/Cargo.toml` and `pub mod game_mode;` to `rust/freeton-core/src/lib.rs`.
- Re-use existing `ClientConfig` and `ServerNode`.

**Static Game & Server Catalog:**
- Define `GameRegionGroup` (`Asia`, `Europe`, `Americas` with Vietnamese display labels `"Châu Á"`, `"Châu Âu"`, `"Châu Mỹ"`), `GameServerTarget { id: &'static str, display_name: &'static str, region: GameRegionGroup, probe_host: &'static str, probe_port: u16, latitude: f64, longitude: f64 }` (`80`), and `GameProfile { id: &'static str, display_name: &'static str, servers: &'static [GameServerTarget] }`.
- Expose `pub const GAME_CATALOG: &[GameProfile]` containing `"valorant"` (`"VALORANT"`, 13 AWS DynamoDB `HttpKeepAlive` endpoints, `"ap-hongkong"` default) and `"minecraft"` (`"Minecraft"`, `"mc-hypixel"` -> `mc.hypixel.net:25565`, `MinecraftSlp`), each with geographic `(latitude, longitude)` coordinates.
- Helper lookup functions: `find_game_profile(game_id: &str)` and `find_game_server(game_id: &str, server_id: &str)`.

**Candidate Selection (`select_game_probe_candidates` — Direct-Ping-Aware Adaptive Selection):**
- Signature:
  ```rust
  pub fn select_game_probe_candidates(
      servers: &[ServerNode],
      target: &GameServerTarget,
      user_location: Option<(f64, f64)>,
      direct_ping_ms: Option<f64>,
      max_candidates: usize,
  ) -> Vec<ServerNode>
  ```
- Behavior (pure, deterministic, runs after Direct ping completes inside `run_game_benchmark`):
  1. Filter to servers with non-empty trimmed `entry_ip` and `x25519_public_key`, then deduplicate by trimmed `entry_ip` (retaining best `rank_score`).
  2. Estimate `leg1` (`User -> Node`: measured `ping_ms` or Haversine estimate) and `leg2` (`Node -> GameTarget`: Haversine estimate) + `load * 0.25`.
  3. **Low-Direct Strict Mode** (`direct_ping_ms < 120.0 ms`, e.g., Valorant HK/SG): prune high-ping nodes (`leg1 > direct + 35.0 ms`) and keep only Primary corridor (`<= best_est + 55.0 ms`) + up to `2` Secondary corridor (`<= best_est + 110.0 ms`) nodes, completely skipping distant `US`/`CA`/`EU` detours.
  4. **High-Direct Broad Mode** (`direct_ping_ms >= 120.0 ms` or unreachable, e.g., Hypixel `~205 ms`): retain all qualifying nodes (`leg1 <= direct + 30.0 ms`, falling back if fewer than 4 pass) and select round-robin across ALL qualifying countries (rotating cities within each country), prioritizing both near-user gateways (`SG`/`JP` for Anycast/Spectrum ingress) and near-target gateways (`US`/`CA`), plus remaining regions up to `max_candidates` (`10`).

**Measurement Types & Recommendation Logic:**
- `DirectProbeResult`:
  - `samples_ms: Vec<f64>` (requests `#1..#3`), `median_ms: Option<f64>`, `jitter_ms: Option<f64>` (`max - min` across `#1..#3`), `error: Option<String>`.
- `NodeGameProbeResult`:
  - `server: ServerNode`, `handshake_ms: Option<f64>`, `samples_ms: Vec<f64>`, `median_ms: Option<f64>`, `jitter_ms: Option<f64>`, `error: Option<String>`, `attempts: u8`.
- `GameRecommendation` enum:
  - `UseVpn { node_index: usize, ping_ms: f64, delta_ms: f64 }` (`delta_ms = direct - vpn > 0`, or `delta_ms = 0.0` if Direct failed)
  - `KeepDirect { direct_ms: f64, best_vpn_ms: Option<f64>, delta_ms: Option<f64> }` (`delta_ms` = how much slower best VPN is, or negative savings `< 2.0 ms`)
  - `NoReachablePath`
- `compute_recommendation(direct: &DirectProbeResult, nodes: &[NodeGameProbeResult]) -> GameRecommendation`:
  - Rank reachable VPN nodes by `(median_ms, jitter_ms.unwrap_or(f64::INFINITY), server.load.unwrap_or(50.0), server.name)`.
  - Recommend `UseVpn` iff a reachable VPN node exists AND (`direct.median_ms` is `None` OR `best_vpn_ms + 2.0 <= direct_ms`). *(Assistant's call: `2.0 ms` threshold avoids advising users to turn on full-machine VPN for negligible noise-level differences.)*

**Keep-Alive & WireGuard Probing Engine:**
- Timeouts & constants:
  - `GAME_DNS_TIMEOUT = 2_000 ms`
  - `GAME_WG_HANDSHAKE_TIMEOUT = 2_500 ms`
  - `GAME_HTTP_WARMUP_TIMEOUT = 3_000 ms` (request `#0` — covers Proton exit → AWS TCP connect)
  - `GAME_HTTP_SAMPLE_TIMEOUT = 1_500 ms` (each of requests `#1..#3`)
  - `GAME_MAX_CANDIDATES = 10`
  - `GAME_MAX_ATTEMPTS_PER_NODE = 2` (initial try + 1 automatic retry on failure)
- **Local WG Parameters:** Extract `private_key` (must decode to 32 bytes; zeroize temporary decoded bytes on drop), first IPv4 from `config.address` (fallback `10.2.0.2`), and `config.port` (`u16`, fallback `51820`). Reject cleanly if `private_key` is invalid.
- **DNS Resolution:** Resolve `(target.probe_host, target.probe_port)` to first `Ipv4Addr` once per benchmark run (`GAME_DNS_TIMEOUT`). If DNS fails, abort cleanly with an error reported on the benchmark run.
- **Direct Baseline (`measure_direct_http_keepalive`):** Connect `TcpStream` (`set_nodelay(true)`) to `(target_ip, 80)`, send 4 sequential `HEAD / HTTP/1.1\r\nHost: <probe_host>\r\nConnection: keep-alive\r\n\r\n` requests, read until `\r\n\r\n` per request, discard `#0`, keep `#1..#3`. Retry once if Direct TCP fails on attempt 1.
- **In-Tunnel WireGuard Probe (`probe_node_keepalive`):**
  1. Bind ephemeral `UdpSocket::bind("0.0.0.0:0")`, connect to `(node.entry_ip, wg_port)`.
  2. Create `Tunn::new(secret, peer_pub, None, None, random_u32_24bit, None)` and call `format_handshake_initiation`.
  3. Event loop with `tokio::select!` (`250 ms` `update_timers` tick + UDP recv): feed datagrams to `tunn.decapsulate`, immediately send any `WriteToNetwork` response and drain `tunn.decapsulate(None, &[], ...)` until `Done`, breaking as soon as `tunn.time_since_last_handshake().is_some()`.
  4. Perform 3-way TCP handshake (`SYN` → `SYN-ACK` → `ACK`) to `(target_ip, 80)`, then send 4 sequential `HEAD / HTTP/1.1` requests over that single TCP stream, tracking `client_seq`, `server_seq` using `ip_total_len - ihl - tcp_hlen`, acknowledging received server payload segments, timing `send(PSH+ACK) → recv(bytes containing "HTTP/1.1")`, discarding `#0`, keeping `#1..#3`, and sending a clean `RST` before dropping the socket.
  5. *Edge case:* If the remote server sends `Connection: close` or `FIN` after `#0`, treat that attempt as failed (triggers retry or marks node unreachable) rather than falling back to `SYN-ACK` timing.
- **Orchestrator (`run_game_benchmark`):**
  - Accepts `target: GameServerTarget`, `candidates: Vec<ServerNode>`, `client_config: ClientConfig`, `cancel_rx: watch::Receiver<bool>`, and progress callback `FnMut(GameBenchmarkProgress)` (`Phase::ResolvingDns`, `Phase::MeasuringDirect`, `Phase::DirectComplete(DirectProbeResult)`, `Phase::ProbingNode { index, total, server_name }`, `Phase::NodeComplete { index, total, result }`).
  - Checks `*cancel_rx.borrow()` / `cancel_rx.changed()` between steps and inside socket awaits so cancellation stops within `< 50 ms`.

---

### 5.2 Application State & Background Worker (`rust/freeton-app/src/state.rs`)

- **View Enum:** Add `AppView::GameMode` (`view_id_salt` `"game_mode"`). Add `pub fn show_game_mode_view(&mut self)` (requires `is_logged_in`, otherwise redirects to `Login`).
- **Cancellation Token:** Reuse `CancelTokenRegistry` (or a dedicated `game_mode_cancel: Option<(u64, watch::Sender<bool>)>`) + `game_mode_generation: u64`.
- **Game Mode UI State on `AppState`:**
  - `game_mode_game_id: String` (default `"valorant"`)
  - `game_mode_server_id: String` (default `"ap-hongkong"`)
  - `game_mode_scanning: bool`
  - `game_mode_status_text: String`
  - `game_mode_progress_done: usize`, `game_mode_progress_total: usize`
  - `game_mode_direct: Option<DirectProbeResult>`
  - `game_mode_results: Vec<NodeGameProbeResult>` (sorted live or after each update: reachable nodes ascending by `median_ms`, then failed/pending nodes)
  - `game_mode_error: Option<String>`
  - `game_mode_pending_scan_after_disconnect: bool`
- **`UiCommand` Variants:**
  - `StartGameBenchmark { generation: u64, auth_generation: u64, game_id: String, server_id: String, candidates: Vec<ServerNode> }`
  - `CancelGameBenchmark { generation: u64 }`
- **`WorkerEvent` Variants:**
  - `GameBenchmarkProgress { generation: u64, auth_generation: u64, status_text: String, done: usize, total: usize }`
  - `GameBenchmarkDirectResult { generation: u64, auth_generation: u64, direct: DirectProbeResult }`
  - `GameBenchmarkNodeResult { generation: u64, auth_generation: u64, result: NodeGameProbeResult, done: usize, total: usize }`
  - `GameBenchmarkFinished { generation: u64, auth_generation: u64, error: Option<String> }`
- **State Transitions & Guards:**
  - `start_game_benchmark(&mut self)`:
    - Guard `!is_logged_in` → `show_login_view()`, `closing` → return, `all_free_servers.is_empty()` → `start_scan()`, `tunnel_running || is_connecting_vpn` → return (UI shows the active-VPN disconnect prompt instead).
    - Compute `candidates = select_game_probe_candidates(&self.all_free_servers, GAME_MAX_CANDIDATES)`.
    - Increment `game_mode_generation`, reset `game_mode_direct` / `game_mode_results` / `game_mode_error`, set `game_mode_scanning = true`, emit `UiCommand::StartGameBenchmark`.
  - `disconnect_and_start_game_benchmark(&mut self)`:
    - Sets `game_mode_pending_scan_after_disconnect = true` and calls `self.disconnect_vpn()`.
    - On `WorkerEvent::DisconnectSucceeded`: if `game_mode_pending_scan_after_disconnect` is `true`, clear it and call `self.start_game_benchmark()`.
    - On `WorkerEvent::DisconnectFailed`: clear `game_mode_pending_scan_after_disconnect = false`.
  - `cancel_game_benchmark(&mut self)` (called by Stop button, `request_logout`, `connect_to_server`, and `ShutdownOnExit`): sends `true` on active cancel channel, clears `game_mode_scanning = false`, and increments `game_mode_generation` so any late events are dropped.
  - **Worker Key Ensure (`handle_start_game_benchmark`):** Before probing, check `deps.proton.current_config()` (or stored `ClientConfig`); if `!cfg.has_usable_key(WG_KEY_REFRESH_WINDOW_SECS)`, call `deps.proton.ensure_wg_key(false)` (emitting `WgKeyRefreshed` on success, or `SessionExpired` + aborting on expired auth, or finishing with a friendly error if key fetch fails). Then run `run_game_benchmark(...)`.

---

### 5.3 UI Design (`ui/mod.rs`, `ui/m3.rs`, `ui/game_mode.rs`)

- **Top Bar (`ui/mod.rs`):**
  - Insert `M3Icon::Gamepad` (`30.0 × 30.0`) in `render_top_bar` right-to-left layout between `Refresh` and the account chip (so visual order left-to-right on the right side is: `[Account Chip] [Gamepad] [Refresh] [Close]`).
  - Highlight icon tint with `pal.primary` when `state.current_view == AppView::GameMode` or `state.game_mode_scanning`, otherwise `pal.on_surface_variant`.
  - Include `gamepad_resp.rect` in `bounds = bounds.union(...)` so window dragging excludes the button cleanly.
  - Clicking toggles between `AppView::GameMode` (`state.show_game_mode_view()`) and `AppView::Home` (`state.show_home_view()`).
  - Reduce account chip max width to `96.0` to guarantee zero overlap with `"Freeton VPN / by pishun"` and preserve top-bar empty-space window drag clearance.

- **Icon (`ui/m3.rs`):**
  - Add `M3Icon::Gamepad` variant and procedural vector drawing: sleek rounded pill controller capsule + crisp D-pad cross on the left + 2 staggered action dots on the right.

- **`GameMode` 3-Step Wizard View (`ui/game_mode.rs`, fitting `362 × 530` below top bar, animated with horizontal slide + fade transitions):**
  1. **Step 1 — Chọn Game (`GameModeStep::SelectGame`):**
     - Header Row: `M3Icon::ArrowBack` (returns to `Home`) + `"Chế độ Game"` + `"Bước 1/3"` pill badge.
     - Scrollable list (`ScrollArea::vertical`) of clickable `68px` game button-cards (`GAME_CATALOG`). Each card displays a `42×42` game logo (`paint_valorant_logo`: `#FF4655` squircle + white `V`; `paint_minecraft_logo`: pixel Grass Block), game title, server count subtitle, and right chevron. Clicking a game navigates to Step 2.
  2. **Step 2 — Chọn Server (`GameModeStep::SelectServer`):**
     - Header Row: `M3Icon::ArrowBack` (returns to Step 1) + `24×24` game logo + `"<Game> • Chọn Server"` + `"Bước 2/3"` pill badge.
     - Region filter chip row (`m3_filter_chip`): `"Châu Á"`, `"Châu Âu"`, `"Châu Mỹ"`, `"Tất cả"`, auto-preselected to the user's current country/location group via `default_region_for_location`.
     - Scrollable list (`ScrollArea::vertical`) of clickable `50px` server button-cards showing server name, region + probe endpoint, and `"Đo ngay"` cue. Clicking a server sets selection, transitions to Step 3, and auto-starts the benchmark if VPN is off.
  3. **Step 3 — Đo Ping & So Sánh (`GameModeStep::Benchmark`):**
     - Header Row: `M3Icon::ArrowBack` (cancels active scan if running and returns to Step 2) + `24×24` game logo + selected server name/region + `"Bước 3/3"` pill badge.
     - Scrollable body (`ScrollArea::vertical`):
       - *If `tunnel_running && !game_mode_scanning`:* Warning card `"VPN đang bật"` + `"Ngắt VPN & đo ngay"` tonal button (`disconnect_and_start_game_benchmark`).
       - *Else if `game_mode_scanning`:* Progress card with live status text, `"Dừng đo"` button (`cancel_game_benchmark`), and linear progress bar.
       - *Else if idle with no results:* Ready card with `"Bắt đầu đo"` button (`start_game_benchmark`).
       - *When `game_mode_direct.is_some()`:* Recommendation Hero Card (`UseVpn` with 1-click `"Kết nối <node>"`, `KeepDirect`, or `NoReachablePath`), pinned `"Không bật VPN (Direct)"` baseline row, `"Đo lại"` button, and sorted node result rows showing rank, country/load, median ping, delta vs Direct (`-X ms` / `+X ms`), and per-node `"Kết nối"` button.

---

## 6. Verification & Testing Strategy

1. **`freeton-core` unit tests (`cargo test -p freeton-core`):**
   - `GAME_CATALOG` integrity (unique game/server IDs, non-empty `probe_host`, port `80`, `"valorant"` + `"ap-hongkong"` present).
   - `select_game_probe_candidates`: deduplicates empty keys/IPs, ensures country breadth first (6 countries), respects max 2 distinct `entry_ip`s per `(country, city)` up to `max_candidates`.
   - `compute_recommendation`: verifies `UseVpn` when `vpn + 2.0 <= direct`, `KeepDirect` when `direct <= vpn + 1.5`, `UseVpn` when Direct fails and VPN succeeds, `NoReachablePath` when all fail, and tie-breaking by jitter/load.
   - IPv4 + TCP packet builder & checksum test: verifies RFC IPv4 header checksum and TCP pseudo-header checksum evaluate to `0` across header/pseudo-header, and verifies parsing `tcp_payload_len` from IPv4 `Total Length` even with trailing padding.
   - Local loopback mock TCP Keep-Alive test: spawns a local `TcpListener` responding `HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n` on keep-alive across 4 requests and verifies `measure_direct_http_keepalive` discards `#0` and returns 3 valid samples (`#1..#3`).
   - Cancellation test: verifies passing a cancelled `watch::Receiver<bool>` aborts `run_game_benchmark` cleanly without hanging.
2. **`freeton-app` unit & headless UI tests (`cargo test -p freeton-app`):**
   - State machine tests: `start_game_benchmark` guards (not logged in, VPN active), `disconnect_and_start_game_benchmark` triggers scan on `DisconnectSucceeded` and clears on `DisconnectFailed`, `cancel_game_benchmark` / `request_logout` / `connect_to_server` cancels active scan and drops stale generation events.
   - Headless `egui::Context::run_ui` layout tests inside `390×610`:
     - Home view with new top-bar `M3Icon::Gamepad` button still fits cleanly with zero overlap.
     - `GameMode` view renders cleanly across all states (idle, VPN-active warning, scanning progress, `UseVpn` recommendation with rows, `KeepDirect` recommendation) within `390×610`.
3. **Full Workspace Verification & Live Manual Smoke Check:**
   - `cargo test --manifest-path rust/Cargo.toml --workspace`
   - Manual run of `FreetonVPN.exe` on Windows: open Game Mode via top-bar Gamepad icon, run Valorant Hong Kong & Singapore benchmarks with host network unaffected, verify results & 1-click connect.

---

## 7. What's Left to the Builder

- Exact procedural vector coordinates for `M3Icon::Gamepad` inside `ui/m3.rs`.
- Exact internal spacing, font sizes, and row card padding inside `ui/game_mode.rs` (matching `ui/drawer.rs` / `ui/home.rs` visual language).
- Internal helper decomposition and IPv4/TCP parsing structure inside `freeton-core/src/game_mode.rs`.
- Specific mock server fixtures and synthetic `ServerNode` test data values in unit tests.
