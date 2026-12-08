# Game Mode: Roblox Support Design

- **Date:** 2026-12-07
- **Status:** Approved

## 1. Intent & Why
Add **Roblox** to Freeton VPN's Game Mode wizard so players can benchmark end-to-end latency across **Direct**, **Proton Free** nodes, and **Cloudflare WARP / WARP+** toward the regional datacenter closest to their desired Roblox match region before toggling full-machine VPN.

## 2. Reverse-Engineering Findings & Constraints
Static inspection of local Roblox artifacts (`RobloxStudioBeta.exe` `0.749.0.7491426`, `flag_cache.dat`, and Player log `0.748.0.7481526`) established:
- In-game **Performance Stats → Ping (`Data Ping`)** is Replicator-layer `RbxTransport` QUIC/RakNet RTT over an authenticated game-join session (`JoinTicket`), with no unauthenticated pre-join endpoint.
- Legacy `lms.roblox.com/recipe` reporting is disabled (`DFFlagLmsDisableReporting2 = True`) and NXDOMAIN.
- Pre-join **STUN PoP probing (`RbxTransportStunPopProbe`)** bursts UDP probes to 26 global TURN PoPs fetched dynamically via authenticated `/v4/rcc/turn-auth/` (`DFFlagPopLatencyUseAllRegionsTurnFromVoiceService = True`).

## 3. Non-Goals / Guardrails
- Do not read or reuse user Roblox auth cookies/tokens to call internal `/v4/rcc/turn-auth/` endpoints.
- Do not hardcode fragile `128.116.x.x` BGP subnet tables or parse local Roblox logs unless explicitly needed later.

## 4. Approaches Considered
- **Approach A (Chosen): Regional Cloud PoP Catalog (`HttpKeepAlive`):** Probe 12 major Roblox datacenter hubs (`Singapore`, `Hong Kong`, `Tokyo`, `Mumbai`, `Sydney`, `Frankfurt`, `London`, `Paris`, `Stockholm`, `US West`, `US East`, `São Paulo`) via `GameProbeProtocol::HttpKeepAlive` through `boringtun`. Fast, reliable, and reuses the existing corridor ranking and UI flow.
- **Approach B (Rejected):** Approach A + parsing `%LOCALAPPDATA%\Roblox\logs` for current `128.116.x.x` session IP. Unnecessary maintenance burden as Roblox rotates AS22697 subnets.
- **Approach C (Rejected):** Authenticated TURN STUN 26-PoP probing. Requires coupling Freeton VPN to Roblox session credentials.

## 5. Architecture Changes
- **`freeton-core/src/game_mode.rs`:** Add `ROBLOX_SERVERS` (12 regional targets across Asia, Europe, Americas, with `rb-singapore` first for APAC default) and register `"roblox"` in `GAME_CATALOG`.
- **`freeton-app/assets/games/roblox.png` + `freeton-app/src/ui/game_mode.rs`:** Normalize the official tilted-square Roblox icon to `128×128` RGBA PNG, embed via `include_bytes!`, decode/cache in `game_logo_texture`, and update Step 1 helper copy and unit/layout tests.
