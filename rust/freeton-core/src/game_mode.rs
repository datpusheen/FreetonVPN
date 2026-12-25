use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use boringtun::noise::{Tunn, TunnResult};
use boringtun::x25519::{PublicKey, StaticSecret};
use rand::RngExt as _;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{lookup_host, TcpStream, UdpSocket};
use tokio::sync::watch;
use tracing::{debug, info, warn};
use zeroize::Zeroizing;

use crate::api::ServerNode;
use crate::storage::ClientConfig;
use crate::warp::{is_warp_server, WarpProfile};

/// Direct ping threshold (ms) separating Low-Direct Strict Mode (`< 120 ms`) from
/// High-Direct Broad Mode (`>= 120 ms` or failed direct probe).
pub const HIGH_DIRECT_PING_THRESHOLD_MS: f64 = 120.0;

/// Maximum Leg 1 (`User -> Node`) slack (ms) over `direct_ping_ms` allowed in Low-Direct Strict Mode.
const LOW_DIRECT_LEG1_SLACK_MS: f64 = 35.0;

/// Minimum Leg 1 ceiling (ms) in Low-Direct Strict Mode so nearby regional countries (e.g., JP at
/// ~75-100 ms from VN) remain eligible even when `direct_ping_ms` is ultra-low (~25-35 ms).
const LOW_DIRECT_LEG1_FLOOR_MS: f64 = 120.0;

/// Maximum Leg 1 (`User -> Node`) slack (ms) over `direct_ping_ms` allowed in High-Direct Broad Mode.
const HIGH_DIRECT_LEG1_SLACK_MS: f64 = 30.0;

/// Priority boost offset (ms) allowing near-user gateways (`SG`/`JP`) to rank alongside
/// near-target gateways (`US`/`CA`) in High-Direct Broad Mode (e.g., Anycast/Spectrum early ingress).
const NEAR_USER_PRIORITY_OFFSET_MS: f64 = 130.0;

/// Maximum slack (ms) over the best estimated path RTT to stay in the Primary probing corridor.
pub const PRIMARY_CORRIDOR_SLACK_MS: f64 = 60.0;

/// Maximum slack (ms) over the best estimated path RTT to qualify as a Secondary backup node.
pub const SECONDARY_CORRIDOR_SLACK_MS: f64 = 110.0;

/// Maximum number of Secondary corridor backup nodes appended when Primary has fewer than `max_candidates`.
pub const SECONDARY_BACKUP_CAP: usize = 2;

/// Approximate RTT contribution per km (~87 km/ms RTT including typical fiber/submarine cable detours).
const GEO_MS_PER_KM: f64 = 0.0115;

const EARTH_RADIUS_KM: f64 = 6_371.0;

/// Maximum candidate Proton Free nodes probed in a single Game Mode benchmark run.
pub const GAME_MAX_CANDIDATES: usize = 10;

/// Maximum probe attempts per candidate node (1 initial try + 1 automatic retry).
pub const GAME_MAX_ATTEMPTS_PER_NODE: u8 = 2;

/// Timeout for resolving the target game probe hostname to IPv4.
pub const GAME_DNS_TIMEOUT: Duration = Duration::from_millis(2_000);

/// Timeout for establishing a WireGuard Noise handshake in userspace.
pub const GAME_WG_HANDSHAKE_TIMEOUT: Duration = Duration::from_millis(2_500);

/// Timeout for HTTP Keep-Alive warm-up request `#0` (covers exit-node → AWS TCP connect).
pub const GAME_HTTP_WARMUP_TIMEOUT: Duration = Duration::from_millis(3_000);

/// Timeout for each measured HTTP Keep-Alive sample request (`#1..#3`).
pub const GAME_HTTP_SAMPLE_TIMEOUT: Duration = Duration::from_millis(1_500);

/// Timeout for receiving the Minecraft SLP Handshake + Status warm-up response.
pub const GAME_MC_STATUS_TIMEOUT: Duration = Duration::from_millis(4_500);

/// Timeout for each measured Minecraft SLP Ping/Pong sample (`#0..#2`).
pub const GAME_MC_PING_TIMEOUT: Duration = Duration::from_millis(2_000);

/// Minimum latency improvement (ms) required before recommending full-machine VPN over Direct.
pub const VPN_RECOMMENDATION_MIN_SAVING_MS: f64 = 2.0;

const KEEP_ALIVE_REQUEST_COUNT: usize = 4; // 1 warm-up (#0) + 3 measured (#1..#3)
const MC_PING_SAMPLE_COUNT: usize = 3;
const MAX_MC_PACKET_BYTES: usize = 256 * 1024;

/// Geographic grouping for game server regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameRegionGroup {
    Asia,
    Europe,
    Americas,
}

impl GameRegionGroup {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Asia => "Châu Á",
            Self::Europe => "Châu Âu",
            Self::Americas => "Châu Mỹ",
        }
    }
}

/// Probe protocol used to measure end-to-end RTT to a game server target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameProbeProtocol {
    HttpKeepAlive,
    MinecraftSlp,
}

/// Static definition of a game server region and its verified probe endpoint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameServerTarget {
    pub id: &'static str,
    pub display_name: &'static str,
    pub region: GameRegionGroup,
    pub probe_host: &'static str,
    pub probe_port: u16,
    pub protocol: GameProbeProtocol,
    pub latitude: f64,
    pub longitude: f64,
}

/// Static game entry in `GAME_CATALOG`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameProfile {
    pub id: &'static str,
    pub display_name: &'static str,
    pub servers: &'static [GameServerTarget],
}

const VALORANT_SERVERS: &[GameServerTarget] = &[
    // Châu Á (AP/KR — default group, Hong Kong first)
    GameServerTarget {
        id: "ap-hongkong",
        display_name: "Hong Kong",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 22.32,
        longitude: 114.17,
    },
    GameServerTarget {
        id: "ap-singapore",
        display_name: "Singapore",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-southeast-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 1.35,
        longitude: 103.82,
    },
    GameServerTarget {
        id: "ap-tokyo",
        display_name: "Tokyo",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-northeast-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 35.68,
        longitude: 139.69,
    },
    GameServerTarget {
        id: "ap-mumbai",
        display_name: "Mumbai",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-south-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 19.08,
        longitude: 72.88,
    },
    GameServerTarget {
        id: "ap-sydney",
        display_name: "Sydney",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-southeast-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: -33.87,
        longitude: 151.21,
    },
    GameServerTarget {
        id: "kr-seoul",
        display_name: "Seoul",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-northeast-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 37.57,
        longitude: 126.98,
    },
    // Châu Âu (EU)
    GameServerTarget {
        id: "eu-frankfurt",
        display_name: "Frankfurt",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-central-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 50.11,
        longitude: 8.68,
    },
    GameServerTarget {
        id: "eu-london",
        display_name: "London",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-west-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 51.51,
        longitude: -0.13,
    },
    GameServerTarget {
        id: "eu-paris",
        display_name: "Paris",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-west-3.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 48.86,
        longitude: 2.35,
    },
    GameServerTarget {
        id: "eu-stockholm",
        display_name: "Stockholm",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-north-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 59.33,
        longitude: 18.07,
    },
    // Châu Mỹ (NA/SA)
    GameServerTarget {
        id: "na-oregon",
        display_name: "US West (Oregon)",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.us-west-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 45.84,
        longitude: -119.70,
    },
    GameServerTarget {
        id: "na-virginia",
        display_name: "US East (Virginia)",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.us-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 39.04,
        longitude: -77.49,
    },
    GameServerTarget {
        id: "br-saopaulo",
        display_name: "São Paulo",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.sa-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: -23.55,
        longitude: -46.63,
    },
];

const MINECRAFT_SERVERS: &[GameServerTarget] = &[GameServerTarget {
    id: "mc-hypixel",
    display_name: "Hypixel (US)",
    region: GameRegionGroup::Americas,
    probe_host: "mc.hypixel.net",
    probe_port: 25565,
    protocol: GameProbeProtocol::MinecraftSlp,
    latitude: 41.88,
    longitude: -87.63,
}];

const ROBLOX_SERVERS: &[GameServerTarget] = &[
    // Châu Á (Singapore first — primary SEA Roblox datacenter hub)
    GameServerTarget {
        id: "rb-singapore",
        display_name: "Singapore",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-southeast-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 1.35,
        longitude: 103.82,
    },
    GameServerTarget {
        id: "rb-hongkong",
        display_name: "Hong Kong",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 22.32,
        longitude: 114.17,
    },
    GameServerTarget {
        id: "rb-tokyo",
        display_name: "Tokyo",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-northeast-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 35.68,
        longitude: 139.69,
    },
    GameServerTarget {
        id: "rb-mumbai",
        display_name: "Mumbai",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-south-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 19.08,
        longitude: 72.88,
    },
    GameServerTarget {
        id: "rb-sydney",
        display_name: "Sydney",
        region: GameRegionGroup::Asia,
        probe_host: "dynamodb.ap-southeast-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: -33.87,
        longitude: 151.21,
    },
    // Châu Âu (EU)
    GameServerTarget {
        id: "rb-frankfurt",
        display_name: "Frankfurt",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-central-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 50.11,
        longitude: 8.68,
    },
    GameServerTarget {
        id: "rb-london",
        display_name: "London",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-west-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 51.51,
        longitude: -0.13,
    },
    GameServerTarget {
        id: "rb-paris",
        display_name: "Paris",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-west-3.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 48.86,
        longitude: 2.35,
    },
    GameServerTarget {
        id: "rb-stockholm",
        display_name: "Stockholm",
        region: GameRegionGroup::Europe,
        probe_host: "dynamodb.eu-north-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 59.33,
        longitude: 18.07,
    },
    // Châu Mỹ (Americas)
    GameServerTarget {
        id: "rb-us-west",
        display_name: "US West (Oregon)",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.us-west-2.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 45.84,
        longitude: -119.70,
    },
    GameServerTarget {
        id: "rb-us-east",
        display_name: "US East (Virginia)",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.us-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: 39.04,
        longitude: -77.49,
    },
    GameServerTarget {
        id: "rb-saopaulo",
        display_name: "São Paulo",
        region: GameRegionGroup::Americas,
        probe_host: "dynamodb.sa-east-1.amazonaws.com",
        probe_port: 80,
        protocol: GameProbeProtocol::HttpKeepAlive,
        latitude: -23.55,
        longitude: -46.63,
    },
];

/// Extensible catalog of supported games and regional servers.
pub const GAME_CATALOG: &[GameProfile] = &[
    GameProfile {
        id: "valorant",
        display_name: "VALORANT",
        servers: VALORANT_SERVERS,
    },
    GameProfile {
        id: "minecraft",
        display_name: "Minecraft",
        servers: MINECRAFT_SERVERS,
    },
    GameProfile {
        id: "roblox",
        display_name: "Roblox",
        servers: ROBLOX_SERVERS,
    },
];

/// Looks up a game profile by `game_id`.
pub fn find_game_profile(game_id: &str) -> Option<&'static GameProfile> {
    GAME_CATALOG.iter().find(|g| g.id == game_id)
}

/// Looks up a server target inside a game profile by `(game_id, server_id)`.
pub fn find_game_server(game_id: &str, server_id: &str) -> Option<&'static GameServerTarget> {
    find_game_profile(game_id)?
        .servers
        .iter()
        .find(|s| s.id == server_id)
}

/// Maps the user's current country code (ISO-2) or geographic coordinates to the best default
/// `GameRegionGroup` (`Asia` / `Europe` / `Americas`), falling back to `GameRegionGroup::Asia`.
pub fn default_region_for_location(
    country_code: Option<&str>,
    coords: Option<(f64, f64)>,
) -> GameRegionGroup {
    if let Some(raw) = country_code {
        match raw.trim().to_ascii_uppercase().as_str() {
            // APAC / Asia
            "VN" | "SG" | "JP" | "KR" | "HK" | "TW" | "TH" | "MY" | "ID" | "PH" | "IN" | "AU"
            | "NZ" | "CN" | "MO" | "KH" | "LA" | "MM" | "BN" | "BD" | "PK" | "LK" | "NP" | "MN"
            | "KZ" | "UZ" => return GameRegionGroup::Asia,
            // Americas
            "US" | "CA" | "MX" | "BR" | "AR" | "CL" | "CO" | "PE" | "EC" | "VE" | "UY" | "PY"
            | "BO" | "CR" | "PA" | "GT" | "HN" | "SV" | "NI" | "DO" | "PR" | "JM" | "TT" => {
                return GameRegionGroup::Americas;
            }
            // Europe / EMEA
            "DE" | "FR" | "GB" | "UK" | "NL" | "CH" | "RO" | "PL" | "NO" | "SE" | "FI" | "DK"
            | "IT" | "ES" | "PT" | "AT" | "BE" | "CZ" | "SK" | "HU" | "IE" | "GR" | "BG" | "HR"
            | "RS" | "UA" | "LT" | "LV" | "EE" | "SI" | "LU" | "IS" | "TR" | "IL" | "AE" | "SA"
            | "ZA" | "EG" | "MA" => return GameRegionGroup::Europe,
            _ => {}
        }
    }

    if let Some((lat, lon)) = coords {
        if lat.is_finite()
            && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
        {
            if let Some(nearest) = VALORANT_SERVERS.iter().min_by(|a, b| {
                haversine_km(lat, lon, a.latitude, a.longitude)
                    .total_cmp(&haversine_km(lat, lon, b.latitude, b.longitude))
            }) {
                return nearest.region;
            }
        }
    }

    GameRegionGroup::Asia
}

/// Baseline direct-connection (VPN OFF) probe result.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DirectProbeResult {
    pub samples_ms: Vec<f64>,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub error: Option<String>,
}

/// End-to-end probe result through a single Proton Free WireGuard node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeGameProbeResult {
    pub server: ServerNode,
    pub handshake_ms: Option<f64>,
    pub samples_ms: Vec<f64>,
    pub median_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub error: Option<String>,
    pub attempts: u8,
}

/// Final recommendation comparing Direct (VPN OFF) vs probed Proton nodes.
#[derive(Debug, Clone, PartialEq)]
pub enum GameRecommendation {
    UseVpn {
        node_index: usize,
        ping_ms: f64,
        delta_ms: f64,
    },
    KeepDirect {
        direct_ms: f64,
        best_vpn_ms: Option<f64>,
        delta_ms: Option<f64>,
    },
    NoReachablePath,
}

/// Progress events emitted sequentially by `run_game_benchmark`.
#[derive(Debug, Clone)]
pub enum GameBenchmarkProgress {
    ResolvingDns,
    MeasuringDirect,
    DirectComplete(DirectProbeResult),
    ProbingNode {
        index: usize,
        total: usize,
        server_name: String,
    },
    NodeComplete {
        index: usize,
        total: usize,
        result: NodeGameProbeResult,
    },
}

fn is_valid_ms(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}

fn summarize_samples(samples: &[f64]) -> (Option<f64>, Option<f64>) {
    let mut clean: Vec<f64> = samples.iter().copied().filter(|v| is_valid_ms(*v)).collect();
    if clean.is_empty() {
        return (None, None);
    }
    clean.sort_by(f64::total_cmp);
    let mid = clean.len() / 2;
    let median = if clean.len() % 2 == 1 {
        clean[mid]
    } else {
        (clean[mid - 1] + clean[mid]) / 2.0
    };
    let jitter = clean.last().copied().unwrap_or(median) - clean.first().copied().unwrap_or(median);
    (Some(median), Some(jitter.max(0.0)))
}

fn load_or_penalty(node: &ServerNode) -> f64 {
    node.load.filter(|v| v.is_finite()).unwrap_or(50.0)
}

fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (r_lat1, r_lon1) = (lat1.to_radians(), lon1.to_radians());
    let (r_lat2, r_lon2) = (lat2.to_radians(), lon2.to_radians());
    let dlat = r_lat2 - r_lat1;
    let dlon = r_lon2 - r_lon1;
    let sin_lat = (dlat * 0.5).sin();
    let sin_lon = (dlon * 0.5).sin();
    let a = sin_lat * sin_lat + r_lat1.cos() * r_lat2.cos() * sin_lon * sin_lon;
    let c = 2.0 * a.clamp(0.0, 1.0).sqrt().asin();
    EARTH_RADIUS_KM * c
}

fn geo_rtt_ms(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    haversine_km(lat1, lon1, lat2, lon2) * GEO_MS_PER_KM
}

fn country_centroid(code: &str) -> Option<(f64, f64)> {
    match code {
        "SG" => Some((1.35, 103.82)),
        "JP" => Some((35.68, 139.69)),
        "KR" => Some((37.57, 126.98)),
        "HK" => Some((22.32, 114.17)),
        "TW" => Some((25.03, 121.57)),
        "IN" => Some((19.08, 72.88)),
        "AU" => Some((-33.87, 151.21)),
        "MY" => Some((3.14, 101.69)),
        "VN" => Some((21.03, 105.85)),
        "TH" => Some((13.76, 100.50)),
        "ID" => Some((-6.21, 106.85)),
        "PH" => Some((14.60, 120.98)),
        "NL" => Some((52.37, 4.90)),
        "DE" => Some((50.11, 8.68)),
        "FR" => Some((48.86, 2.35)),
        "GB" | "UK" => Some((51.51, -0.13)),
        "CH" => Some((47.37, 8.54)),
        "RO" => Some((44.43, 26.10)),
        "PL" => Some((52.23, 21.01)),
        "NO" => Some((59.91, 10.75)),
        "SE" => Some((59.33, 18.07)),
        "IT" => Some((45.46, 9.19)),
        "ES" => Some((40.42, -3.70)),
        "AT" => Some((48.21, 16.37)),
        "BE" => Some((50.85, 4.35)),
        "CZ" => Some((50.08, 14.44)),
        "DK" => Some((55.68, 12.57)),
        "FI" => Some((60.17, 24.94)),
        "IE" => Some((53.35, -6.26)),
        "PT" => Some((38.72, -9.14)),
        "US" => Some((39.83, -98.58)),
        "CA" => Some((45.42, -75.70)),
        "MX" => Some((19.43, -99.13)),
        "BR" => Some((-23.55, -46.63)),
        "CL" => Some((-33.45, -70.67)),
        "AR" => Some((-34.60, -58.38)),
        "CO" => Some((4.71, -74.07)),
        _ => None,
    }
}

fn resolve_node_coords(node: &ServerNode) -> Option<(f64, f64)> {
    if let (Some(lat), Some(lon)) = (node.latitude, node.longitude) {
        if lat.is_finite()
            && lon.is_finite()
            && (-90.0..=90.0).contains(&lat)
            && (-180.0..=180.0).contains(&lon)
        {
            return Some((lat, lon));
        }
    }
    let code = node.country.trim().to_ascii_uppercase();
    country_centroid(&code)
}

fn estimate_node_path_rtt(
    node: &ServerNode,
    target_lat: f64,
    target_lon: f64,
    user_location: Option<(f64, f64)>,
) -> (f64, f64, f64) {
    let node_coords = resolve_node_coords(node);
    let leg1 = if let Some(ping) = node.ping_ms.filter(|v| is_valid_ms(*v)) {
        ping
    } else if let (Some((u_lat, u_lon)), Some((n_lat, n_lon))) = (user_location, node_coords) {
        geo_rtt_ms(u_lat, u_lon, n_lat, n_lon)
    } else {
        120.0
    };
    let leg2 = if let Some((n_lat, n_lon)) = node_coords {
        geo_rtt_ms(n_lat, n_lon, target_lat, target_lon)
    } else {
        120.0
    };
    let estimated_rtt_ms = leg1 + leg2;
    let rank_score_ms = estimated_rtt_ms + load_or_penalty(node) * 0.25;
    (leg1, estimated_rtt_ms, rank_score_ms)
}

#[derive(Clone)]
struct ScoredCandidate {
    node: ServerNode,
    leg1_ms: f64,
    estimated_rtt_ms: f64,
    rank_score_ms: f64,
}

impl ScoredCandidate {
    fn effective_priority(&self, prioritize_near_user: bool) -> f64 {
        if prioritize_near_user {
            self.estimated_rtt_ms
                .min(self.leg1_ms + NEAR_USER_PRIORITY_OFFSET_MS)
                + load_or_penalty(&self.node) * 0.25
        } else {
            self.rank_score_ms
        }
    }
}

fn pick_country_round_robin(
    pool: Vec<ScoredCandidate>,
    limit: usize,
    prioritize_near_user: bool,
) -> Vec<ServerNode> {
    if limit == 0 || pool.is_empty() {
        return Vec::new();
    }

    let mut countries_map: HashMap<String, Vec<ScoredCandidate>> = HashMap::new();
    for cand in pool {
        let country_key = cand.node.country.trim().to_ascii_uppercase();
        countries_map.entry(country_key).or_default().push(cand);
    }

    // Within each country, rotate across distinct cities first so multi-pick countries explore city diversity.
    let mut country_queues: Vec<Vec<ScoredCandidate>> = countries_map
        .into_values()
        .map(|items| {
            let mut cities_map: HashMap<String, Vec<ScoredCandidate>> = HashMap::new();
            for cand in items {
                cities_map
                    .entry(cand.node.city.trim().to_ascii_lowercase())
                    .or_default()
                    .push(cand);
            }
            let mut city_vecs: Vec<Vec<ScoredCandidate>> = cities_map
                .into_values()
                .map(|mut cands| {
                    cands.sort_by(|a, b| {
                        a.effective_priority(prioritize_near_user)
                            .total_cmp(&b.effective_priority(prioritize_near_user))
                            .then_with(|| a.rank_score_ms.total_cmp(&b.rank_score_ms))
                            .then_with(|| a.node.name.cmp(&b.node.name))
                    });
                    cands
                })
                .collect();
            city_vecs.sort_by(|a, b| {
                a[0].effective_priority(prioritize_near_user)
                    .total_cmp(&b[0].effective_priority(prioritize_near_user))
                    .then_with(|| a[0].rank_score_ms.total_cmp(&b[0].rank_score_ms))
                    .then_with(|| a[0].node.name.cmp(&b[0].node.name))
            });

            let total_in_country: usize = city_vecs.iter().map(Vec::len).sum();
            let mut interleaved = Vec::with_capacity(total_in_country);
            let mut depth = 0usize;
            while interleaved.len() < total_in_country {
                let mut added = false;
                for cvec in &city_vecs {
                    if let Some(cand) = cvec.get(depth) {
                        interleaved.push(cand.clone());
                        added = true;
                    }
                }
                if !added {
                    break;
                }
                depth += 1;
            }
            interleaved
        })
        .collect();

    country_queues.sort_by(|a, b| {
        a[0].effective_priority(prioritize_near_user)
            .total_cmp(&b[0].effective_priority(prioritize_near_user))
            .then_with(|| a[0].rank_score_ms.total_cmp(&b[0].rank_score_ms))
            .then_with(|| a[0].node.name.cmp(&b[0].node.name))
    });

    let mut picked = Vec::with_capacity(limit);
    let mut depth = 0usize;
    while picked.len() < limit {
        let mut added_any = false;
        for queue in &country_queues {
            if picked.len() >= limit {
                break;
            }
            if let Some(cand) = queue.get(depth) {
                picked.push(cand.clone());
                added_any = true;
            }
        }
        if !added_any {
            break;
        }
        depth += 1;
    }

    picked.sort_by(|a, b| {
        a.effective_priority(prioritize_near_user)
            .total_cmp(&b.effective_priority(prioritize_near_user))
            .then_with(|| a.rank_score_ms.total_cmp(&b.rank_score_ms))
            .then_with(|| a.node.name.cmp(&b.node.name))
    });
    picked.into_iter().map(|c| c.node).collect()
}

/// Selects up to `max_candidates` usable Proton WireGuard nodes for Game Mode probing using
/// **Direct-Ping-Aware Adaptive Selection**:
/// - Deduplicates physical endpoints by `entry_ip` (retaining best `rank_score` per IP).
/// - **Low-Direct Strict Mode** (`direct_ping_ms < 120 ms`): prunes high-ping nodes
///   (`leg1 > direct + 35 ms`) and focuses all slots on Primary (`<= best_est + 55 ms`) + up to
///   2 Secondary (`<= best_est + 110 ms`) corridor nodes so distant US/CA/EU detours are skipped.
/// - **High-Direct Broad Mode** (`direct_ping_ms >= 120 ms` or `None`): retains all qualifying
///   nodes (`leg1 <= direct + 30 ms`) and probes round-robin across ALL countries (rotating cities
///   within each country), prioritizing both near-user gateways (SG/JP) and near-target gateways (US/CA).
pub fn select_game_probe_candidates(
    servers: &[ServerNode],
    target: &GameServerTarget,
    user_location: Option<(f64, f64)>,
    direct_ping_ms: Option<f64>,
    max_candidates: usize,
) -> Vec<ServerNode> {
    select_game_probe_candidates_at(
        servers,
        target.latitude,
        target.longitude,
        user_location,
        direct_ping_ms,
        max_candidates,
    )
}

pub fn select_game_probe_candidates_at(
    servers: &[ServerNode],
    target_lat: f64,
    target_lon: f64,
    user_location: Option<(f64, f64)>,
    direct_ping_ms: Option<f64>,
    max_candidates: usize,
) -> Vec<ServerNode> {
    if max_candidates == 0 {
        return Vec::new();
    }

    let mut by_ip: HashMap<String, ScoredCandidate> = HashMap::new();
    for srv in servers {
        let ip = srv.entry_ip.trim();
        if ip.is_empty() || srv.x25519_public_key.trim().is_empty() {
            continue;
        }
        let (leg1_ms, estimated_rtt_ms, rank_score_ms) =
            estimate_node_path_rtt(srv, target_lat, target_lon, user_location);
        let cand = ScoredCandidate {
            node: srv.clone(),
            leg1_ms,
            estimated_rtt_ms,
            rank_score_ms,
        };
        match by_ip.get_mut(ip) {
            Some(existing) => {
                let better = cand
                    .rank_score_ms
                    .total_cmp(&existing.rank_score_ms)
                    .then_with(|| cand.node.name.cmp(&existing.node.name))
                    .is_lt();
                if better {
                    *existing = cand;
                }
            }
            None => {
                by_ip.insert(ip.to_owned(), cand);
            }
        }
    }

    if by_ip.is_empty() {
        return Vec::new();
    }

    let deduped: Vec<ScoredCandidate> = by_ip.into_values().collect();
    let best_warp = deduped
        .iter()
        .filter(|c| is_warp_server(&c.node))
        .min_by(|a, b| a.rank_score_ms.total_cmp(&b.rank_score_ms))
        .map(|c| c.node.clone());
    let valid_direct = direct_ping_ms.filter(|v| is_valid_ms(*v));

    if let Some(d_ms) = valid_direct.filter(|&d| d < HIGH_DIRECT_PING_THRESHOLD_MS) {
        // Low-Direct Strict Mode: prune high-ping nodes & off-corridor detours.
        let strict_cap = (d_ms + LOW_DIRECT_LEG1_SLACK_MS).max(LOW_DIRECT_LEG1_FLOOR_MS);
        let filtered: Vec<ScoredCandidate> = deduped
            .iter()
            .filter(|c| c.leg1_ms <= strict_cap)
            .cloned()
            .collect();
        let pool = if filtered.is_empty() {
            deduped
        } else {
            filtered
        };

        let best_est = pool
            .iter()
            .map(|c| c.estimated_rtt_ms)
            .fold(f64::INFINITY, f64::min);
        let primary_cutoff = best_est + PRIMARY_CORRIDOR_SLACK_MS;
        let secondary_cutoff = best_est + SECONDARY_CORRIDOR_SLACK_MS;

        let mut primary = Vec::new();
        let mut secondary = Vec::new();
        for cand in pool {
            if cand.estimated_rtt_ms <= primary_cutoff {
                primary.push(cand);
            } else if cand.estimated_rtt_ms <= secondary_cutoff {
                secondary.push(cand);
            }
        }

        let mut chosen = pick_country_round_robin(primary, max_candidates, false);
        if chosen.len() < max_candidates && !secondary.is_empty() {
            let backup_limit = (max_candidates - chosen.len()).min(SECONDARY_BACKUP_CAP);
            chosen.extend(pick_country_round_robin(secondary, backup_limit, false));
        }
        return ensure_warp_included(chosen, best_warp, max_candidates);
    }

    // High-Direct Broad Mode: keep all qualifying countries so both near-user & near-target routes are probed.
    let pool = if let Some(d_ms) = valid_direct {
        let cap = d_ms + HIGH_DIRECT_LEG1_SLACK_MS;
        let filtered: Vec<ScoredCandidate> = deduped
            .iter()
            .filter(|c| c.leg1_ms <= cap)
            .cloned()
            .collect();
        if filtered.len() >= 4.min(deduped.len()) {
            filtered
        } else {
            deduped
        }
    } else {
        deduped
    };

    ensure_warp_included(
        pick_country_round_robin(pool, max_candidates, true),
        best_warp,
        max_candidates,
    )
}

fn ensure_warp_included(
    mut chosen: Vec<ServerNode>,
    best_warp: Option<ServerNode>,
    max_candidates: usize,
) -> Vec<ServerNode> {
    let Some(warp) = best_warp else {
        return chosen;
    };
    if chosen.iter().any(is_warp_server) {
        return chosen;
    }
    if chosen.len() < max_candidates {
        chosen.push(warp);
    } else if max_candidates >= 2 && !chosen.is_empty() {
        let last = chosen.len() - 1;
        chosen[last] = warp;
    }
    chosen
}

fn node_sort_cmp(a: &NodeGameProbeResult, b: &NodeGameProbeResult) -> std::cmp::Ordering {
    match (
        a.median_ms.filter(|v| is_valid_ms(*v)),
        b.median_ms.filter(|v| is_valid_ms(*v)),
    ) {
        (Some(ma), Some(mb)) => ma
            .total_cmp(&mb)
            .then_with(|| {
                a.jitter_ms
                    .filter(|v| is_valid_ms(*v))
                    .unwrap_or(f64::INFINITY)
                    .total_cmp(
                        &b.jitter_ms
                            .filter(|v| is_valid_ms(*v))
                            .unwrap_or(f64::INFINITY),
                    )
            })
            .then_with(|| load_or_penalty(&a.server).total_cmp(&load_or_penalty(&b.server)))
            .then_with(|| a.server.name.cmp(&b.server.name)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.server.name.cmp(&b.server.name),
    }
}

/// Sorts node probe results in place: reachable lowest-median first, unreachable at bottom by name.
pub fn sort_node_results(results: &mut [NodeGameProbeResult]) {
    results.sort_by(node_sort_cmp);
}

/// Computes the VPN ON vs OFF recommendation from Direct baseline and probed Proton node results.
pub fn compute_recommendation(
    direct: &DirectProbeResult,
    nodes: &[NodeGameProbeResult],
) -> GameRecommendation {
    let direct_valid = direct.median_ms.filter(|v| is_valid_ms(*v));

    let best_node = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.median_ms.is_some_and(is_valid_ms))
        .min_by(|(_, a), (_, b)| node_sort_cmp(a, b));

    match (direct_valid, best_node) {
        (None, None) => GameRecommendation::NoReachablePath,
        (None, Some((idx, node))) => {
            let ping_ms = node.median_ms.unwrap_or(0.0);
            GameRecommendation::UseVpn {
                node_index: idx,
                ping_ms,
                delta_ms: 0.0,
            }
        }
        (Some(direct_ms), None) => GameRecommendation::KeepDirect {
            direct_ms,
            best_vpn_ms: None,
            delta_ms: None,
        },
        (Some(direct_ms), Some((idx, node))) => {
            let vpn_ms = node.median_ms.unwrap_or(f64::INFINITY);
            if vpn_ms + VPN_RECOMMENDATION_MIN_SAVING_MS <= direct_ms {
                GameRecommendation::UseVpn {
                    node_index: idx,
                    ping_ms: vpn_ms,
                    delta_ms: direct_ms - vpn_ms,
                }
            } else {
                GameRecommendation::KeepDirect {
                    direct_ms,
                    best_vpn_ms: Some(vpn_ms),
                    delta_ms: Some(vpn_ms - direct_ms),
                }
            }
        }
    }
}

/// Parses the first IPv4 address from a WireGuard `Address` string, falling back to `10.2.0.2`.
pub fn parse_first_ipv4(address: &str) -> Ipv4Addr {
    for part in address.split(',') {
        let token = part.trim();
        let ip_str = token.split('/').next().unwrap_or("").trim();
        if let Ok(IpAddr::V4(v4)) = ip_str.parse::<IpAddr>() {
            return v4;
        }
    }
    Ipv4Addr::new(10, 2, 0, 2)
}

/// Parses WireGuard endpoint port from `ClientConfig.port`, falling back to `51820`.
pub fn parse_wg_port(port: &str) -> u16 {
    port.trim()
        .parse::<u16>()
        .ok()
        .filter(|&p| p > 0)
        .unwrap_or(51820)
}

/// Decodes a base64 32-byte WireGuard key into zeroizing memory.
pub fn decode_wg_key_32(b64: &str) -> Result<Zeroizing<[u8; 32]>, String> {
    let bytes = Zeroizing::new(
        STANDARD
            .decode(b64.trim())
            .map_err(|_| "Khóa WireGuard không hợp lệ (base64)".to_owned())?,
    );
    if bytes.len() != 32 {
        return Err(format!(
            "Khóa WireGuard phải dài 32 byte, nhận được {} byte",
            bytes.len()
        ));
    }
    let mut arr = Zeroizing::new([0u8; 32]);
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

/// Computes RFC 1071 ones'-complement Internet checksum.
pub fn internet_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        let word = u16::from_be_bytes([data[i], data[i + 1]]);
        sum += u32::from(word);
        i += 2;
    }
    if i < data.len() {
        sum += u32::from(data[i]) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Builds an IPv4 + TCP packet with valid IPv4 header and TCP pseudo-header checksums.
pub fn build_ipv4_tcp_payload_packet(
    src_ip: Ipv4Addr,
    dst_ip: Ipv4Addr,
    src_port: u16,
    dst_port: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    ip_id: u16,
    payload: &[u8],
) -> Vec<u8> {
    let total_len = 40 + payload.len();
    let tcp_len = 20 + payload.len();
    let mut pkt = vec![0u8; total_len];

    pkt[0] = 0x45;
    pkt[1] = 0x00;
    pkt[2..4].copy_from_slice(&(total_len as u16).to_be_bytes());
    pkt[4..6].copy_from_slice(&ip_id.to_be_bytes());
    pkt[6..8].copy_from_slice(&0x4000u16.to_be_bytes());
    pkt[8] = 64;
    pkt[9] = 6;
    pkt[10..12].copy_from_slice(&[0, 0]);
    pkt[12..16].copy_from_slice(&src_ip.octets());
    pkt[16..20].copy_from_slice(&dst_ip.octets());

    let ip_csum = internet_checksum(&pkt[0..20]);
    pkt[10..12].copy_from_slice(&ip_csum.to_be_bytes());

    pkt[20..22].copy_from_slice(&src_port.to_be_bytes());
    pkt[22..24].copy_from_slice(&dst_port.to_be_bytes());
    pkt[24..28].copy_from_slice(&seq.to_be_bytes());
    pkt[28..32].copy_from_slice(&ack.to_be_bytes());
    pkt[32] = 0x50;
    pkt[33] = flags;
    pkt[34..36].copy_from_slice(&65535u16.to_be_bytes());
    pkt[36..38].copy_from_slice(&[0, 0]);
    pkt[38..40].copy_from_slice(&[0, 0]);
    pkt[40..].copy_from_slice(payload);

    let mut pseudo = Vec::with_capacity(12 + tcp_len);
    pseudo.extend_from_slice(&src_ip.octets());
    pseudo.extend_from_slice(&dst_ip.octets());
    pseudo.push(0);
    pseudo.push(6);
    pseudo.extend_from_slice(&(tcp_len as u16).to_be_bytes());
    pseudo.extend_from_slice(&pkt[20..]);

    let tcp_csum = internet_checksum(&pseudo);
    pkt[36..38].copy_from_slice(&tcp_csum.to_be_bytes());

    pkt
}

#[derive(Debug, Clone, Copy)]
struct ParsedTcpSegment<'a> {
    sport: u16,
    dport: u16,
    seq: u32,
    ack: u32,
    flags: u8,
    payload: &'a [u8],
}

fn parse_ipv4_tcp_segment<'a>(
    ip_pkt: &'a [u8],
    expected_src: Ipv4Addr,
    expected_dst: Ipv4Addr,
) -> Option<ParsedTcpSegment<'a>> {
    if ip_pkt.len() < 40 || (ip_pkt[0] >> 4) != 4 {
        return None;
    }
    let ihl = usize::from(ip_pkt[0] & 0x0F) * 4;
    let ip_total_len = usize::from(u16::from_be_bytes([ip_pkt[2], ip_pkt[3]]));
    if ihl < 20 || ip_total_len > ip_pkt.len() || ip_total_len < ihl + 20 {
        return None;
    }
    if ip_pkt[9] != 6 {
        return None;
    }
    let src = Ipv4Addr::new(ip_pkt[12], ip_pkt[13], ip_pkt[14], ip_pkt[15]);
    let dst = Ipv4Addr::new(ip_pkt[16], ip_pkt[17], ip_pkt[18], ip_pkt[19]);
    if src != expected_src || dst != expected_dst {
        return None;
    }
    let tcp = &ip_pkt[ihl..ip_total_len];
    let tcp_hlen = usize::from(tcp[12] >> 4) * 4;
    if tcp_hlen < 20 || tcp.len() < tcp_hlen {
        return None;
    }
    Some(ParsedTcpSegment {
        sport: u16::from_be_bytes([tcp[0], tcp[1]]),
        dport: u16::from_be_bytes([tcp[2], tcp[3]]),
        seq: u32::from_be_bytes([tcp[4], tcp[5], tcp[6], tcp[7]]),
        ack: u32::from_be_bytes([tcp[8], tcp[9], tcp[10], tcp[11]]),
        flags: tcp[13],
        payload: &tcp[tcp_hlen..],
    })
}

async fn resolve_ipv4_endpoint(
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> Result<Ipv4Addr, String> {
    if *cancel_rx.borrow() {
        return Err("Đã hủy đo ping".to_owned());
    }
    let lookup_fut = tokio::time::timeout(GAME_DNS_TIMEOUT, lookup_host((host, port)));
    let res = tokio::select! {
        biased;
        _ = wait_cancelled(cancel_rx) => return Err("Đã hủy đo ping".to_owned()),
        r = lookup_fut => r,
    };
    let addrs = res
        .map_err(|_| format!("Hết thời gian phân giải DNS cho {host}"))?
        .map_err(|e| format!("Lỗi DNS cho {host}: {e}"))?;
    addrs
        .into_iter()
        .find_map(|addr| match addr {
            SocketAddr::V4(v4) => Some(*v4.ip()),
            SocketAddr::V6(_) => None,
        })
        .ok_or_else(|| format!("Không tìm thấy địa chỉ IPv4 cho {host}"))
}

async fn wait_cancelled(cancel_rx: &mut watch::Receiver<bool>) {
    if *cancel_rx.borrow() {
        return;
    }
    while cancel_rx.changed().await.is_ok() {
        if *cancel_rx.borrow() {
            return;
        }
    }
    std::future::pending::<()>().await;
}

fn contains_header_end(buf: &[u8]) -> bool {
    buf.windows(4).any(|w| w == b"\r\n\r\n")
}

fn encode_mc_varint(mut v: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(5);
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return out;
        }
        out.push(b | 0x80);
    }
}

fn decode_mc_varint(buf: &[u8]) -> Result<Option<(usize, usize)>, &'static str> {
    let mut val = 0u32;
    let mut shift = 0u32;
    for (idx, &byte) in buf.iter().enumerate() {
        val |= u32::from(byte & 0x7F) << shift;
        if (byte & 0x80) == 0 {
            return Ok(Some((val as usize, idx + 1)));
        }
        shift += 7;
        if shift >= 35 {
            return Err("VarInt Minecraft không hợp lệ");
        }
    }
    Ok(None)
}

fn take_mc_packet(buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, &'static str> {
    let Some((pkt_len, hdr_len)) = decode_mc_varint(buf)? else {
        return Ok(None);
    };
    if pkt_len > MAX_MC_PACKET_BYTES {
        return Err("Gói tin Minecraft vượt quá giới hạn");
    }
    let total = hdr_len + pkt_len;
    if buf.len() < total {
        return Ok(None);
    }
    let payload = buf[hdr_len..total].to_vec();
    buf.drain(..total);
    Ok(Some(payload))
}

fn build_mc_handshake_and_status(host: &str, port: u16) -> Vec<u8> {
    let host_bytes = host.as_bytes();
    let mut hs_body = Vec::with_capacity(8 + host_bytes.len());
    hs_body.push(0x00); // Handshake packet ID
    hs_body.extend_from_slice(&encode_mc_varint(765)); // 1.20.4 protocol version
    hs_body.extend_from_slice(&encode_mc_varint(host_bytes.len() as u32));
    hs_body.extend_from_slice(host_bytes);
    hs_body.extend_from_slice(&port.to_be_bytes());
    hs_body.push(0x01); // Next state = Status

    let mut out = encode_mc_varint(hs_body.len() as u32);
    out.extend_from_slice(&hs_body);
    out.extend_from_slice(&[0x01, 0x00]); // Status Request (length=1, id=0x00)
    out
}

fn build_mc_ping_packet(payload: u64) -> [u8; 10] {
    let mut pkt = [0u8; 10];
    pkt[0] = 0x09; // Packet length = 9 bytes (1 byte ID + 8 bytes i64)
    pkt[1] = 0x01; // Ping Request ID
    pkt[2..10].copy_from_slice(&payload.to_be_bytes());
    pkt
}

fn is_matching_mc_pong(pkt: &[u8], payload: u64) -> bool {
    pkt.len() == 9 && pkt[0] == 0x01 && pkt[1..9] == payload.to_be_bytes()
}

struct TcpReassembler {
    next_seq: u32,
    pending: HashMap<u32, Vec<u8>>,
    stream: Vec<u8>,
}

impl TcpReassembler {
    fn new(initial_server_seq: u32) -> Self {
        Self {
            next_seq: initial_server_seq,
            pending: HashMap::new(),
            stream: Vec::with_capacity(2048),
        }
    }

    fn push_segment(&mut self, seq: u32, data: &[u8]) -> bool {
        if data.is_empty() {
            return false;
        }
        let rel = seq.wrapping_sub(self.next_seq) as i32;
        if rel <= 0 {
            let overlap = (-rel) as usize;
            if overlap >= data.len() {
                return false;
            }
            self.stream.extend_from_slice(&data[overlap..]);
            self.next_seq = self.next_seq.wrapping_add((data.len() - overlap) as u32);
        } else {
            if self.pending.len() < 64 {
                self.pending
                    .entry(seq)
                    .and_modify(|existing| {
                        if data.len() > existing.len() {
                            *existing = data.to_vec();
                        }
                    })
                    .or_insert_with(|| data.to_vec());
            }
            return false;
        }

        loop {
            let matching_key = self
                .pending
                .keys()
                .copied()
                .find(|k| (k.wrapping_sub(self.next_seq) as i32) <= 0);
            let Some(k) = matching_key else {
                break;
            };
            if let Some(chunk) = self.pending.remove(&k) {
                let rel_k = k.wrapping_sub(self.next_seq) as i32;
                let overlap = (-rel_k) as usize;
                if overlap < chunk.len() {
                    self.stream.extend_from_slice(&chunk[overlap..]);
                    self.next_seq = self.next_seq.wrapping_add((chunk.len() - overlap) as u32);
                }
            }
        }
        true
    }
}

fn contains_connection_close(buf: &[u8]) -> bool {
    String::from_utf8_lossy(buf)
        .to_ascii_lowercase()
        .contains("connection: close")
}

async fn measure_direct_once(
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> DirectProbeResult {
    let mut res = DirectProbeResult::default();
    let addr = SocketAddr::V4(SocketAddrV4::new(target_ip, port));

    let connect_res = tokio::select! {
        biased;
        _ = wait_cancelled(cancel_rx) => {
            res.error = Some("Đã hủy đo ping".to_owned());
            return res;
        }
        r = tokio::time::timeout(GAME_HTTP_WARMUP_TIMEOUT, TcpStream::connect(addr)) => r,
    };
    let mut stream = match connect_res {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            res.error = Some(format!("Không kết nối được trực tiếp: {e}"));
            return res;
        }
        Err(_) => {
            res.error = Some("Hết thời gian kết nối trực tiếp".to_owned());
            return res;
        }
    };
    let _ = stream.set_nodelay(true);

    let req = format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: keep-alive\r\n\r\n");
    let mut measured = Vec::with_capacity(KEEP_ALIVE_REQUEST_COUNT - 1);

    for req_idx in 0..KEEP_ALIVE_REQUEST_COUNT {
        let timeout = if req_idx == 0 {
            GAME_HTTP_WARMUP_TIMEOUT
        } else {
            GAME_HTTP_SAMPLE_TIMEOUT
        };
        let req_start = Instant::now();
        let write_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel_rx) => {
                res.error = Some("Đã hủy đo ping".to_owned());
                return res;
            }
            r = tokio::time::timeout(timeout, stream.write_all(req.as_bytes())) => r,
        };
        match write_res {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                res.error = Some(format!("Lỗi gửi HTTP trực tiếp (#{req_idx}): {e}"));
                return res;
            }
            Err(_) => {
                res.error = Some(format!("Timeout gửi HTTP trực tiếp (#{req_idx})"));
                return res;
            }
        }

        let mut resp_buf = Vec::with_capacity(512);
        let mut tmp = [0u8; 512];
        let mut first_resp_ms: Option<f64> = None;
        let deadline = req_start + timeout;

        loop {
            let now = Instant::now();
            if now >= deadline {
                res.error = Some(format!("Timeout chờ phản hồi trực tiếp (#{req_idx})"));
                return res;
            }
            let rem = deadline - now;
            let read_res = tokio::select! {
                biased;
                _ = wait_cancelled(cancel_rx) => {
                    res.error = Some("Đã hủy đo ping".to_owned());
                    return res;
                }
                r = tokio::time::timeout(rem, stream.read(&mut tmp)) => r,
            };
            match read_res {
                Ok(Ok(0)) => {
                    res.error = Some(format!("Server đóng kết nối sớm ở lượt #{req_idx}"));
                    return res;
                }
                Ok(Ok(n)) => {
                    if first_resp_ms.is_none() {
                        first_resp_ms = Some(req_start.elapsed().as_secs_f64() * 1000.0);
                    }
                    resp_buf.extend_from_slice(&tmp[..n]);
                    if contains_header_end(&resp_buf) {
                        if contains_connection_close(&resp_buf) && req_idx + 1 < KEEP_ALIVE_REQUEST_COUNT {
                            res.error = Some(format!("Server trả Connection: close ở lượt #{req_idx}"));
                            return res;
                        }
                        if req_idx >= 1 {
                            if let Some(ms) = first_resp_ms {
                                measured.push(ms);
                            }
                        }
                        break;
                    }
                }
                Ok(Err(e)) => {
                    res.error = Some(format!("Lỗi đọc phản hồi trực tiếp (#{req_idx}): {e}"));
                    return res;
                }
                Err(_) => {
                    res.error = Some(format!("Timeout chờ phản hồi trực tiếp (#{req_idx})"));
                    return res;
                }
            }
        }
    }

    let (median_ms, jitter_ms) = summarize_samples(&measured);
    res.samples_ms = measured;
    res.median_ms = median_ms;
    res.jitter_ms = jitter_ms;
    if res.median_ms.is_none() {
        res.error = Some("Không thu đủ mẫu Keep-Alive trực tiếp".to_owned());
    }
    res
}

/// Measures Direct (VPN OFF) HTTP/1.1 Keep-Alive RTT (`HEAD /`, 4 requests, median of `#1..#3`),
/// retrying once if the initial attempt fails.
pub async fn measure_direct_http_keepalive(
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> DirectProbeResult {
    let first = measure_direct_once(target_ip, host, port, cancel_rx).await;
    if first.median_ms.is_some() || *cancel_rx.borrow() {
        return first;
    }
    debug!(host, err = ?first.error, "Direct HTTP Keep-Alive probe failed; retrying once");
    measure_direct_once(target_ip, host, port, cancel_rx).await
}

async fn measure_direct_minecraft_slp_once(
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> DirectProbeResult {
    let mut res = DirectProbeResult::default();
    let addr = SocketAddr::V4(SocketAddrV4::new(target_ip, port));

    let connect_res = tokio::select! {
        biased;
        _ = wait_cancelled(cancel_rx) => {
            res.error = Some("Đã hủy đo ping".to_owned());
            return res;
        }
        r = tokio::time::timeout(GAME_MC_STATUS_TIMEOUT, TcpStream::connect(addr)) => r,
    };
    let mut stream = match connect_res {
        Ok(Ok(s)) => s,
        Ok(Err(e)) => {
            res.error = Some(format!("Không kết nối được trực tiếp tới Minecraft: {e}"));
            return res;
        }
        Err(_) => {
            res.error = Some("Hết thời gian kết nối trực tiếp tới Minecraft".to_owned());
            return res;
        }
    };
    let _ = stream.set_nodelay(true);

    let hs_status = build_mc_handshake_and_status(host, port);
    let write_res = tokio::select! {
        biased;
        _ = wait_cancelled(cancel_rx) => {
            res.error = Some("Đã hủy đo ping".to_owned());
            return res;
        }
        r = tokio::time::timeout(GAME_MC_STATUS_TIMEOUT, stream.write_all(&hs_status)) => r,
    };
    match write_res {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            res.error = Some(format!("Lỗi gửi Handshake Minecraft: {e}"));
            return res;
        }
        Err(_) => {
            res.error = Some("Timeout gửi Handshake Minecraft".to_owned());
            return res;
        }
    }

    let mut mc_buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let status_deadline = Instant::now() + GAME_MC_STATUS_TIMEOUT;
    loop {
        match take_mc_packet(&mut mc_buf) {
            Ok(Some(pkt)) => {
                if pkt.first() == Some(&0x00) {
                    break;
                }
                res.error = Some("Phản hồi Status Minecraft không hợp lệ".to_owned());
                return res;
            }
            Ok(None) => {}
            Err(err) => {
                res.error = Some(err.to_owned());
                return res;
            }
        }

        let now = Instant::now();
        if now >= status_deadline {
            res.error = Some("Timeout chờ Status Minecraft trực tiếp".to_owned());
            return res;
        }
        let rem = status_deadline - now;
        let read_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel_rx) => {
                res.error = Some("Đã hủy đo ping".to_owned());
                return res;
            }
            r = tokio::time::timeout(rem, stream.read(&mut tmp)) => r,
        };
        match read_res {
            Ok(Ok(0)) => {
                res.error = Some("Server Minecraft đóng kết nối sớm khi đọc Status".to_owned());
                return res;
            }
            Ok(Ok(n)) => mc_buf.extend_from_slice(&tmp[..n]),
            Ok(Err(e)) => {
                res.error = Some(format!("Lỗi đọc Status Minecraft trực tiếp: {e}"));
                return res;
            }
            Err(_) => {
                res.error = Some("Timeout chờ Status Minecraft trực tiếp".to_owned());
                return res;
            }
        }
    }

    let mut measured = Vec::with_capacity(MC_PING_SAMPLE_COUNT);
    for idx in 0..MC_PING_SAMPLE_COUNT {
        let payload = 0x4652_4545_544F_4E00u64 + idx as u64;
        let ping_pkt = build_mc_ping_packet(payload);
        let req_start = Instant::now();
        let write_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel_rx) => {
                res.error = Some("Đã hủy đo ping".to_owned());
                return res;
            }
            r = tokio::time::timeout(GAME_MC_PING_TIMEOUT, stream.write_all(&ping_pkt)) => r,
        };
        match write_res {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                res.error = Some(format!("Lỗi gửi Ping Minecraft (#{idx}): {e}"));
                return res;
            }
            Err(_) => {
                res.error = Some(format!("Timeout gửi Ping Minecraft (#{idx})"));
                return res;
            }
        }

        let ping_deadline = req_start + GAME_MC_PING_TIMEOUT;
        loop {
            match take_mc_packet(&mut mc_buf) {
                Ok(Some(pkt)) => {
                    if is_matching_mc_pong(&pkt, payload) {
                        measured.push(req_start.elapsed().as_secs_f64() * 1000.0);
                        break;
                    }
                    res.error = Some(format!("Phản hồi Pong Minecraft không khớp (#{idx})"));
                    return res;
                }
                Ok(None) => {}
                Err(err) => {
                    res.error = Some(err.to_owned());
                    return res;
                }
            }

            let now = Instant::now();
            if now >= ping_deadline {
                res.error = Some(format!("Timeout chờ Pong Minecraft (#{idx})"));
                return res;
            }
            let rem = ping_deadline - now;
            let read_res = tokio::select! {
                biased;
                _ = wait_cancelled(cancel_rx) => {
                    res.error = Some("Đã hủy đo ping".to_owned());
                    return res;
                }
                r = tokio::time::timeout(rem, stream.read(&mut tmp)) => r,
            };
            match read_res {
                Ok(Ok(0)) => {
                    res.error = Some(format!("Server Minecraft đóng kết nối sớm ở mẫu #{idx}"));
                    return res;
                }
                Ok(Ok(n)) => mc_buf.extend_from_slice(&tmp[..n]),
                Ok(Err(e)) => {
                    res.error = Some(format!("Lỗi đọc Pong Minecraft (#{idx}): {e}"));
                    return res;
                }
                Err(_) => {
                    res.error = Some(format!("Timeout chờ Pong Minecraft (#{idx})"));
                    return res;
                }
            }
        }
    }

    let (median_ms, jitter_ms) = summarize_samples(&measured);
    res.samples_ms = measured;
    res.median_ms = median_ms;
    res.jitter_ms = jitter_ms;
    if res.median_ms.is_none() {
        res.error = Some("Không thu đủ mẫu Ping Minecraft trực tiếp".to_owned());
    }
    res
}

/// Measures Direct (VPN OFF) Minecraft SLP Ping/Pong RTT (`Handshake + Status` warm-up, then
/// 3 sequential `Ping/Pong` samples on the same TCP stream), retrying once on initial failure.
pub async fn measure_direct_minecraft_slp(
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> DirectProbeResult {
    let first = measure_direct_minecraft_slp_once(target_ip, host, port, cancel_rx).await;
    if first.median_ms.is_some() || *cancel_rx.borrow() {
        return first;
    }
    debug!(host, err = ?first.error, "Direct Minecraft SLP probe failed; retrying once");
    measure_direct_minecraft_slp_once(target_ip, host, port, cancel_rx).await
}

async fn drain_empty_decapsulate(tunn: &mut Tunn, sock: &UdpSocket) -> Result<(), String> {
    let mut dec_buf = [0u8; 2048];
    loop {
        match tunn.decapsulate(None, &[], &mut dec_buf) {
            TunnResult::WriteToNetwork(pkt) => {
                sock.send(pkt)
                    .await
                    .map_err(|e| format!("Lỗi gửi UDP WireGuard: {e}"))?;
            }
            TunnResult::Done => break,
            TunnResult::Err(e) => return Err(format!("Lỗi xử lý WireGuard: {e:?}")),
            TunnResult::WriteToTunnelV4(..) | TunnResult::WriteToTunnelV6(..) => break,
        }
    }
    Ok(())
}

async fn send_tunnel_tcp_payload(
    tunn: &mut Tunn,
    sock: &UdpSocket,
    out_buf: &mut [u8],
    local_wg_ip: Ipv4Addr,
    target_ip: Ipv4Addr,
    sport: u16,
    port: u16,
    client_seq: &mut u32,
    server_seq: u32,
    ip_id: &mut u16,
    payload: &[u8],
    step_label: &str,
) -> Result<(), String> {
    *ip_id = ip_id.wrapping_add(1);
    let pkt = build_ipv4_tcp_payload_packet(
        local_wg_ip,
        target_ip,
        sport,
        port,
        *client_seq,
        server_seq,
        0x18,
        *ip_id,
        payload,
    );
    match tunn.encapsulate(&pkt, out_buf) {
        TunnResult::WriteToNetwork(p) => sock
            .send(p)
            .await
            .map(|_| {
                *client_seq = client_seq.wrapping_add(payload.len() as u32);
            })
            .map_err(|e| format!("Lỗi gửi {step_label} qua tunnel: {e}")),
        other => Err(format!("Lỗi đóng gói {step_label}: {other:?}")),
    }
}

#[allow(clippy::too_many_arguments)]
async fn recv_tunnel_tcp_step(
    tunn: &mut Tunn,
    sock: &UdpSocket,
    rx_buf: &mut [u8],
    dec_buf: &mut [u8],
    out_buf: &mut [u8],
    local_wg_ip: Ipv4Addr,
    target_ip: Ipv4Addr,
    sport: u16,
    port: u16,
    client_seq: u32,
    ip_id: &mut u16,
    reassembler: &mut TcpReassembler,
    closed_by_peer: &mut bool,
    first_http_ms: &mut Option<f64>,
    req_start: Instant,
    deadline: Instant,
    timeout_msg: String,
    cancel_rx: &mut watch::Receiver<bool>,
) -> Result<(), String> {
    let now = Instant::now();
    if now >= deadline {
        return Err(timeout_msg);
    }
    let rem = deadline - now;
    let recv_res = tokio::select! {
        biased;
        _ = wait_cancelled(cancel_rx) => {
            return Err("Đã hủy đo ping".to_owned());
        }
        r = tokio::time::timeout(rem, sock.recv(rx_buf)) => r,
    };
    match recv_res {
        Ok(Ok(n)) => match tunn.decapsulate(None, &rx_buf[..n], dec_buf) {
            TunnResult::WriteToNetwork(pkt) => {
                let _ = sock.send(pkt).await;
                let _ = drain_empty_decapsulate(tunn, sock).await;
            }
            TunnResult::WriteToTunnelV4(ip_pkt, _) => {
                if let Some(seg) = parse_ipv4_tcp_segment(ip_pkt, target_ip, local_wg_ip) {
                    if seg.sport == port && seg.dport == sport {
                        if !seg.payload.is_empty() {
                            if first_http_ms.is_none()
                                && seg.payload.windows(8).any(|w| w == b"HTTP/1.1")
                            {
                                *first_http_ms =
                                    Some(req_start.elapsed().as_secs_f64() * 1000.0);
                            }
                            let _ = reassembler.push_segment(seg.seq, seg.payload);
                            *ip_id = ip_id.wrapping_add(1);
                            let ack_pkt = build_ipv4_tcp_payload_packet(
                                local_wg_ip,
                                target_ip,
                                sport,
                                port,
                                client_seq,
                                reassembler.next_seq,
                                0x10,
                                *ip_id,
                                &[],
                            );
                            if let TunnResult::WriteToNetwork(p) =
                                tunn.encapsulate(&ack_pkt, out_buf)
                            {
                                let _ = sock.send(p).await;
                            }
                        }

                        if (seg.flags & 0x05) != 0 {
                            *closed_by_peer = true;
                            if (seg.flags & 0x01) != 0 {
                                reassembler.next_seq = reassembler.next_seq.wrapping_add(1);
                            }
                        }
                    }
                }
            }
            TunnResult::Done | TunnResult::Err(_) | TunnResult::WriteToTunnelV6(..) => {}
        },
        Ok(Err(e)) => return Err(format!("Lỗi UDP khi nhận phản hồi: {e}")),
        Err(_) => return Err(timeout_msg),
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn probe_node_once(
    node: &ServerNode,
    private_key: &[u8; 32],
    local_wg_ip: Ipv4Addr,
    wg_port: u16,
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    protocol: GameProbeProtocol,
    cancel_rx: &mut watch::Receiver<bool>,
) -> NodeGameProbeResult {
    let mut res = NodeGameProbeResult {
        server: node.clone(),
        handshake_ms: None,
        samples_ms: Vec::new(),
        median_ms: None,
        jitter_ms: None,
        error: None,
        attempts: 1,
    };

    let peer_pub_bytes = match decode_wg_key_32(&node.x25519_public_key) {
        Ok(b) => b,
        Err(e) => {
            res.error = Some(e);
            return res;
        }
    };

    let entry_ip: IpAddr = match node.entry_ip.trim().parse() {
        Ok(ip) => ip,
        Err(e) => {
            res.error = Some(format!("IP cổng vào không hợp lệ: {e}"));
            return res;
        }
    };

    let sock = match UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(e) => {
            res.error = Some(format!("Không mở được UDP socket: {e}"));
            return res;
        }
    };
    if let Err(e) = sock.connect(SocketAddr::new(entry_ip, wg_port)).await {
        res.error = Some(format!("Không kết nối UDP tới node: {e}"));
        return res;
    }

    let secret = StaticSecret::from(*private_key);
    let peer_pub = PublicKey::from(*peer_pub_bytes);
    let local_index: u32 = rand::rng().random::<u32>() & 0x00FF_FFFF;
    let mut tunn = Tunn::new(secret, peer_pub, None, None, local_index, None);

    let mut enc_buf = [0u8; 2048];
    let hs_start = Instant::now();
    match tunn.format_handshake_initiation(&mut enc_buf, false) {
        TunnResult::WriteToNetwork(pkt) => {
            if let Err(e) = sock.send(pkt).await {
                res.error = Some(format!("Lỗi gửi handshake: {e}"));
                return res;
            }
        }
        other => {
            res.error = Some(format!("Handshake WireGuard bất thường: {other:?}"));
            return res;
        }
    }

    let mut rx_buf = [0u8; 4096];
    let mut dec_buf = [0u8; 4096];
    let hs_deadline = Instant::now() + GAME_WG_HANDSHAKE_TIMEOUT;
    let mut timer_interval = tokio::time::interval(Duration::from_millis(250));
    timer_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        if tunn.time_since_last_handshake().is_some() {
            res.handshake_ms = Some(hs_start.elapsed().as_secs_f64() * 1000.0);
            break;
        }
        if *cancel_rx.borrow() {
            res.error = Some("Đã hủy đo ping".to_owned());
            return res;
        }
        let now = Instant::now();
        if now >= hs_deadline {
            res.error = Some("Timeout bắt tay WireGuard (2.5s)".to_owned());
            return res;
        }
        let rem = hs_deadline - now;

        tokio::select! {
            biased;
            _ = wait_cancelled(cancel_rx) => {
                res.error = Some("Đã hủy đo ping".to_owned());
                return res;
            }
            recv_res = tokio::time::timeout(rem, sock.recv(&mut rx_buf)) => {
                match recv_res {
                    Ok(Ok(n)) => {
                        match tunn.decapsulate(None, &rx_buf[..n], &mut dec_buf) {
                            TunnResult::WriteToNetwork(pkt) => {
                                if let Err(e) = sock.send(pkt).await {
                                    res.error = Some(format!("Lỗi gửi keepalive WireGuard: {e}"));
                                    return res;
                                }
                                if let Err(e) = drain_empty_decapsulate(&mut tunn, &sock).await {
                                    res.error = Some(e);
                                    return res;
                                }
                            }
                            TunnResult::Done => {}
                            TunnResult::Err(e) => {
                                res.error = Some(format!("Lỗi giải mã handshake: {e:?}"));
                                return res;
                            }
                            TunnResult::WriteToTunnelV4(..) | TunnResult::WriteToTunnelV6(..) => {}
                        }
                    }
                    Ok(Err(e)) => {
                        res.error = Some(format!("Lỗi nhận UDP khi handshake: {e}"));
                        return res;
                    }
                    Err(_) => {
                        res.error = Some("Timeout bắt tay WireGuard (2.5s)".to_owned());
                        return res;
                    }
                }
            }
            _ = timer_interval.tick() => {
                let mut tbuf = [0u8; 2048];
                if let TunnResult::WriteToNetwork(pkt) = tunn.update_timers(&mut tbuf) {
                    let _ = sock.send(pkt).await;
                }
            }
        }
    }

    // Open single TCP connection inside WireGuard tunnel
    let sport: u16 = rand::rng().random_range(40000..60000);
    let mut client_seq: u32 = rand::rng().random();
    let mut ip_id: u16 = rand::rng().random();
    let mut out_buf = [0u8; 2048];

    let syn_pkt = build_ipv4_tcp_payload_packet(
        local_wg_ip,
        target_ip,
        sport,
        port,
        client_seq,
        0,
        0x02,
        ip_id,
        &[],
    );
    match tunn.encapsulate(&syn_pkt, &mut out_buf) {
        TunnResult::WriteToNetwork(pkt) => {
            if let Err(e) = sock.send(pkt).await {
                res.error = Some(format!("Lỗi gửi TCP SYN qua tunnel: {e}"));
                return res;
            }
        }
        other => {
            res.error = Some(format!("Lỗi đóng gói TCP SYN: {other:?}"));
            return res;
        }
    }

    let syn_deadline = Instant::now() + GAME_HTTP_WARMUP_TIMEOUT;
    let server_seq: u32;
    loop {
        let now = Instant::now();
        if now >= syn_deadline {
            res.error = Some("Timeout TCP SYN-ACK qua tunnel".to_owned());
            return res;
        }
        let rem = syn_deadline - now;
        let recv_res = tokio::select! {
            biased;
            _ = wait_cancelled(cancel_rx) => {
                res.error = Some("Đã hủy đo ping".to_owned());
                return res;
            }
            r = tokio::time::timeout(rem, sock.recv(&mut rx_buf)) => r,
        };
        match recv_res {
            Ok(Ok(n)) => match tunn.decapsulate(None, &rx_buf[..n], &mut dec_buf) {
                TunnResult::WriteToNetwork(pkt) => {
                    let _ = sock.send(pkt).await;
                    let _ = drain_empty_decapsulate(&mut tunn, &sock).await;
                }
                TunnResult::WriteToTunnelV4(ip_pkt, _) => {
                    if let Some(seg) = parse_ipv4_tcp_segment(ip_pkt, target_ip, local_wg_ip) {
                        if seg.sport == port
                            && seg.dport == sport
                            && seg.ack == client_seq.wrapping_add(1)
                            && (seg.flags & 0x12) == 0x12
                        {
                            client_seq = client_seq.wrapping_add(1);
                            server_seq = seg.seq.wrapping_add(1);
                            ip_id = ip_id.wrapping_add(1);
                            let ack_pkt = build_ipv4_tcp_payload_packet(
                                local_wg_ip,
                                target_ip,
                                sport,
                                port,
                                client_seq,
                                server_seq,
                                0x10,
                                ip_id,
                                &[],
                            );
                            if let TunnResult::WriteToNetwork(p) =
                                tunn.encapsulate(&ack_pkt, &mut out_buf)
                            {
                                let _ = sock.send(p).await;
                            }
                            break;
                        }
                    }
                }
                TunnResult::Done | TunnResult::Err(_) | TunnResult::WriteToTunnelV6(..) => {}
            },
            Ok(Err(e)) => {
                res.error = Some(format!("Lỗi UDP khi chờ SYN-ACK: {e}"));
                return res;
            }
            Err(_) => {
                res.error = Some("Timeout TCP SYN-ACK qua tunnel".to_owned());
                return res;
            }
        }
    }

    let mut reassembler = TcpReassembler::new(server_seq);
    let mut measured = Vec::with_capacity(KEEP_ALIVE_REQUEST_COUNT);
    let mut closed_by_peer = false;

    match protocol {
        GameProbeProtocol::HttpKeepAlive => {
            let req =
                format!("HEAD / HTTP/1.1\r\nHost: {host}\r\nConnection: keep-alive\r\n\r\n");
            let req_bytes = req.as_bytes();

            for req_idx in 0..KEEP_ALIVE_REQUEST_COUNT {
                let timeout = if req_idx == 0 {
                    GAME_HTTP_WARMUP_TIMEOUT
                } else {
                    GAME_HTTP_SAMPLE_TIMEOUT
                };
                let req_start = Instant::now();
                if let Err(err) = send_tunnel_tcp_payload(
                    &mut tunn,
                    &sock,
                    &mut out_buf,
                    local_wg_ip,
                    target_ip,
                    sport,
                    port,
                    &mut client_seq,
                    reassembler.next_seq,
                    &mut ip_id,
                    req_bytes,
                    &format!("HTTP (#{req_idx})"),
                )
                .await
                {
                    res.error = Some(err);
                    break;
                }

                let mut first_resp_ms: Option<f64> = None;
                let req_deadline = req_start + timeout;

                loop {
                    if contains_header_end(&reassembler.stream) {
                        if contains_connection_close(&reassembler.stream)
                            && req_idx + 1 < KEEP_ALIVE_REQUEST_COUNT
                        {
                            res.error = Some(format!(
                                "Server trả Connection: close ở lượt #{req_idx}"
                            ));
                        } else {
                            if first_resp_ms.is_none() {
                                first_resp_ms =
                                    Some(req_start.elapsed().as_secs_f64() * 1000.0);
                            }
                            if req_idx >= 1 {
                                if let Some(ms) = first_resp_ms {
                                    measured.push(ms);
                                }
                            }
                        }
                        reassembler.stream.clear();
                        break;
                    }

                    if closed_by_peer {
                        res.error =
                            Some(format!("Kết nối bị đóng sớm ở lượt #{req_idx}"));
                        break;
                    }

                    if let Err(err) = recv_tunnel_tcp_step(
                        &mut tunn,
                        &sock,
                        &mut rx_buf,
                        &mut dec_buf,
                        &mut out_buf,
                        local_wg_ip,
                        target_ip,
                        sport,
                        port,
                        client_seq,
                        &mut ip_id,
                        &mut reassembler,
                        &mut closed_by_peer,
                        &mut first_resp_ms,
                        req_start,
                        req_deadline,
                        format!("Timeout HTTP Keep-Alive qua node (#{req_idx})"),
                        cancel_rx,
                    )
                    .await
                    {
                        res.error = Some(err);
                        break;
                    }
                }

                if res.error.is_some() || closed_by_peer {
                    break;
                }
            }
        }
        GameProbeProtocol::MinecraftSlp => {
            let hs_status = build_mc_handshake_and_status(host, port);
            let status_start = Instant::now();
            if let Err(err) = send_tunnel_tcp_payload(
                &mut tunn,
                &sock,
                &mut out_buf,
                local_wg_ip,
                target_ip,
                sport,
                port,
                &mut client_seq,
                reassembler.next_seq,
                &mut ip_id,
                &hs_status,
                "Handshake Minecraft",
            )
            .await
            {
                res.error = Some(err);
            } else {
                let status_deadline = status_start + GAME_MC_STATUS_TIMEOUT;
                let mut dummy_http_ms = None;
                loop {
                    match take_mc_packet(&mut reassembler.stream) {
                        Ok(Some(pkt)) => {
                            if pkt.first() != Some(&0x00) {
                                res.error =
                                    Some("Phản hồi Status Minecraft không hợp lệ".to_owned());
                            }
                            break;
                        }
                        Ok(None) => {}
                        Err(err) => {
                            res.error = Some(err.to_owned());
                            break;
                        }
                    }

                    if closed_by_peer {
                        res.error = Some(
                            "Server Minecraft đóng kết nối sớm khi đọc Status".to_owned(),
                        );
                        break;
                    }

                    if let Err(err) = recv_tunnel_tcp_step(
                        &mut tunn,
                        &sock,
                        &mut rx_buf,
                        &mut dec_buf,
                        &mut out_buf,
                        local_wg_ip,
                        target_ip,
                        sport,
                        port,
                        client_seq,
                        &mut ip_id,
                        &mut reassembler,
                        &mut closed_by_peer,
                        &mut dummy_http_ms,
                        status_start,
                        status_deadline,
                        "Timeout chờ Status Minecraft qua node".to_owned(),
                        cancel_rx,
                    )
                    .await
                    {
                        res.error = Some(err);
                        break;
                    }
                }
            }

            if res.error.is_none() {
                for idx in 0..MC_PING_SAMPLE_COUNT {
                    let payload = 0x4652_4545_544F_4E00u64 + idx as u64;
                    let ping_pkt = build_mc_ping_packet(payload);
                    let req_start = Instant::now();
                    if let Err(err) = send_tunnel_tcp_payload(
                        &mut tunn,
                        &sock,
                        &mut out_buf,
                        local_wg_ip,
                        target_ip,
                        sport,
                        port,
                        &mut client_seq,
                        reassembler.next_seq,
                        &mut ip_id,
                        &ping_pkt,
                        &format!("Ping Minecraft (#{idx})"),
                    )
                    .await
                    {
                        res.error = Some(err);
                        break;
                    }

                    let ping_deadline = req_start + GAME_MC_PING_TIMEOUT;
                    let mut dummy_http_ms = None;
                    loop {
                        match take_mc_packet(&mut reassembler.stream) {
                            Ok(Some(pkt)) => {
                                if is_matching_mc_pong(&pkt, payload) {
                                    measured.push(req_start.elapsed().as_secs_f64() * 1000.0);
                                } else {
                                    res.error = Some(format!(
                                        "Phản hồi Pong Minecraft không khớp (#{idx})"
                                    ));
                                }
                                break;
                            }
                            Ok(None) => {}
                            Err(err) => {
                                res.error = Some(err.to_owned());
                                break;
                            }
                        }

                        if closed_by_peer {
                            res.error = Some(format!(
                                "Server Minecraft đóng kết nối sớm ở mẫu #{idx}"
                            ));
                            break;
                        }

                        if let Err(err) = recv_tunnel_tcp_step(
                            &mut tunn,
                            &sock,
                            &mut rx_buf,
                            &mut dec_buf,
                            &mut out_buf,
                            local_wg_ip,
                            target_ip,
                            sport,
                            port,
                            client_seq,
                            &mut ip_id,
                            &mut reassembler,
                            &mut closed_by_peer,
                            &mut dummy_http_ms,
                            req_start,
                            ping_deadline,
                            format!("Timeout chờ Pong Minecraft qua node (#{idx})"),
                            cancel_rx,
                        )
                        .await
                        {
                            res.error = Some(err);
                            break;
                        }
                    }

                    if res.error.is_some() || closed_by_peer {
                        break;
                    }
                }
            }
        }
    }

    // Send clean TCP RST before dropping the ephemeral socket
    ip_id = ip_id.wrapping_add(1);
    let rst_pkt = build_ipv4_tcp_payload_packet(
        local_wg_ip,
        target_ip,
        sport,
        port,
        client_seq,
        0,
        0x04,
        ip_id,
        &[],
    );
    if let TunnResult::WriteToNetwork(rp) = tunn.encapsulate(&rst_pkt, &mut out_buf) {
        let _ = sock.send(rp).await;
    }

    if res.error.is_none() {
        let (median_ms, jitter_ms) = summarize_samples(&measured);
        res.samples_ms = measured;
        res.median_ms = median_ms;
        res.jitter_ms = jitter_ms;
        if res.median_ms.is_none() {
            res.error = Some("Không thu đủ mẫu đo qua node".to_owned());
        }
    }
    res
}

/// Sends a one-shot plain HTTP `GET {path}` inside an ephemeral `boringtun` WireGuard tunnel
/// (used to detect Cloudflare WARP's active `colo` PoP and RTT without touching host routing).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn probe_http_get_via_tunnel(
    entry_ip: &str,
    peer_pubkey_b64: &str,
    private_key_b64: &str,
    local_wg_ip: Ipv4Addr,
    wg_port: u16,
    target_ip: Ipv4Addr,
    host: &str,
    path: &str,
    timeout: Duration,
) -> Result<(String, f64), String> {
    let priv_bytes = decode_wg_key_32(private_key_b64)?;
    let peer_bytes = decode_wg_key_32(peer_pubkey_b64)?;
    let entry: IpAddr = entry_ip
        .trim()
        .parse()
        .map_err(|e| format!("IP WARP không hợp lệ: {e}"))?;

    let sock = UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| format!("Không mở UDP socket WARP: {e}"))?;
    sock.connect(SocketAddr::new(entry, wg_port))
        .await
        .map_err(|e| format!("Không kết nối UDP tới WARP: {e}"))?;

    let secret = StaticSecret::from(*priv_bytes);
    let peer_pub = PublicKey::from(*peer_bytes);
    let local_index: u32 = rand::rng().random::<u32>() & 0x00FF_FFFF;
    let mut tunn = Tunn::new(secret, peer_pub, None, None, local_index, None);

    let mut enc_buf = [0u8; 2048];
    match tunn.format_handshake_initiation(&mut enc_buf, false) {
        TunnResult::WriteToNetwork(pkt) => {
            sock.send(pkt)
                .await
                .map_err(|e| format!("Lỗi handshake WARP: {e}"))?;
        }
        other => return Err(format!("Handshake WARP bất thường: {other:?}")),
    }

    let mut rx_buf = [0u8; 4096];
    let mut dec_buf = [0u8; 4096];
    let hs_deadline = Instant::now() + GAME_WG_HANDSHAKE_TIMEOUT;
    let mut timer_interval = tokio::time::interval(Duration::from_millis(250));
    timer_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        if tunn.time_since_last_handshake().is_some() {
            break;
        }
        let now = Instant::now();
        if now >= hs_deadline {
            return Err("Timeout bắt tay WARP WireGuard".to_owned());
        }
        tokio::select! {
            recv_res = tokio::time::timeout(hs_deadline - now, sock.recv(&mut rx_buf)) => {
                match recv_res {
                    Ok(Ok(n)) => match tunn.decapsulate(None, &rx_buf[..n], &mut dec_buf) {
                        TunnResult::WriteToNetwork(pkt) => {
                            let _ = sock.send(pkt).await;
                            drain_empty_decapsulate(&mut tunn, &sock).await?;
                        }
                        TunnResult::Err(e) => return Err(format!("Lỗi giải mã WARP: {e:?}")),
                        _ => {}
                    },
                    Ok(Err(e)) => return Err(format!("Lỗi nhận UDP WARP: {e}")),
                    Err(_) => return Err("Timeout bắt tay WARP WireGuard".to_owned()),
                }
            }
            _ = timer_interval.tick() => {
                let mut tbuf = [0u8; 2048];
                if let TunnResult::WriteToNetwork(pkt) = tunn.update_timers(&mut tbuf) {
                    let _ = sock.send(pkt).await;
                }
            }
        }
    }

    let sport: u16 = rand::rng().random_range(40000..60000);
    let mut client_seq: u32 = rand::rng().random();
    let mut ip_id: u16 = rand::rng().random();
    let mut out_buf = [0u8; 2048];
    let syn_pkt = build_ipv4_tcp_payload_packet(
        local_wg_ip,
        target_ip,
        sport,
        80,
        client_seq,
        0,
        0x02,
        ip_id,
        &[],
    );
    if let TunnResult::WriteToNetwork(p) = tunn.encapsulate(&syn_pkt, &mut out_buf) {
        sock.send(p)
            .await
            .map_err(|e| format!("Lỗi gửi SYN WARP: {e}"))?;
    }

    let syn_deadline = Instant::now() + timeout;
    let server_seq: u32;
    loop {
        let now = Instant::now();
        if now >= syn_deadline {
            return Err("Timeout SYN-ACK qua WARP".to_owned());
        }
        match tokio::time::timeout(syn_deadline - now, sock.recv(&mut rx_buf)).await {
            Ok(Ok(n)) => match tunn.decapsulate(None, &rx_buf[..n], &mut dec_buf) {
                TunnResult::WriteToNetwork(pkt) => {
                    let _ = sock.send(pkt).await;
                    let _ = drain_empty_decapsulate(&mut tunn, &sock).await;
                }
                TunnResult::WriteToTunnelV4(ip_pkt, _) => {
                    if let Some(seg) = parse_ipv4_tcp_segment(ip_pkt, target_ip, local_wg_ip) {
                        if seg.sport == 80
                            && seg.dport == sport
                            && seg.ack == client_seq.wrapping_add(1)
                            && (seg.flags & 0x12) == 0x12
                        {
                            client_seq = client_seq.wrapping_add(1);
                            server_seq = seg.seq.wrapping_add(1);
                            ip_id = ip_id.wrapping_add(1);
                            let ack = build_ipv4_tcp_payload_packet(
                                local_wg_ip,
                                target_ip,
                                sport,
                                80,
                                client_seq,
                                server_seq,
                                0x10,
                                ip_id,
                                &[],
                            );
                            if let TunnResult::WriteToNetwork(p) =
                                tunn.encapsulate(&ack, &mut out_buf)
                            {
                                let _ = sock.send(p).await;
                            }
                            break;
                        }
                    }
                }
                _ => {}
            },
            Ok(Err(e)) => return Err(format!("Lỗi UDP khi chờ SYN-ACK WARP: {e}")),
            Err(_) => return Err("Timeout SYN-ACK qua WARP".to_owned()),
        }
    }

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: FreetonVPN\r\nConnection: close\r\n\r\n"
    );
    let mut reassembler = TcpReassembler::new(server_seq);
    let req_start = Instant::now();
    send_tunnel_tcp_payload(
        &mut tunn,
        &sock,
        &mut out_buf,
        local_wg_ip,
        target_ip,
        sport,
        80,
        &mut client_seq,
        reassembler.next_seq,
        &mut ip_id,
        req.as_bytes(),
        "HTTP trace WARP",
    )
    .await?;

    let deadline = req_start + timeout;
    let (_dummy_tx, mut never_cancel) = watch::channel(false);
    let mut closed_by_peer = false;
    let mut first_http_ms = None;

    while !closed_by_peer {
        if let Err(err) = recv_tunnel_tcp_step(
            &mut tunn,
            &sock,
            &mut rx_buf,
            &mut dec_buf,
            &mut out_buf,
            local_wg_ip,
            target_ip,
            sport,
            80,
            client_seq,
            &mut ip_id,
            &mut reassembler,
            &mut closed_by_peer,
            &mut first_http_ms,
            req_start,
            deadline,
            "Timeout nhận trace Cloudflare qua WARP".to_owned(),
            &mut never_cancel,
        )
        .await
        {
            if !reassembler.stream.is_empty() && contains_header_end(&reassembler.stream) {
                break;
            }
            return Err(err);
        }
        if contains_header_end(&reassembler.stream)
            && String::from_utf8_lossy(&reassembler.stream).contains("warp=")
        {
            break;
        }
    }

    ip_id = ip_id.wrapping_add(1);
    let rst = build_ipv4_tcp_payload_packet(
        local_wg_ip,
        target_ip,
        sport,
        80,
        client_seq,
        0,
        0x04,
        ip_id,
        &[],
    );
    if let TunnResult::WriteToNetwork(p) = tunn.encapsulate(&rst, &mut out_buf) {
        let _ = sock.send(p).await;
    }

    let raw = String::from_utf8_lossy(&reassembler.stream);
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_owned())
        .unwrap_or_else(|| raw.into_owned());
    let rtt_ms = first_http_ms.unwrap_or_else(|| req_start.elapsed().as_secs_f64() * 1000.0);
    Ok((body, rtt_ms))
}

/// Probes a single Proton Free node over userspace WireGuard for a specific protocol with 1 automatic retry on failure.
#[allow(clippy::too_many_arguments)]
pub async fn probe_node_for_protocol(
    node: &ServerNode,
    private_key: &[u8; 32],
    local_wg_ip: Ipv4Addr,
    wg_port: u16,
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    protocol: GameProbeProtocol,
    cancel_rx: &mut watch::Receiver<bool>,
) -> NodeGameProbeResult {
    let mut result = probe_node_once(
        node,
        private_key,
        local_wg_ip,
        wg_port,
        target_ip,
        host,
        port,
        protocol,
        cancel_rx,
    )
    .await;

    if result.median_ms.is_some() || *cancel_rx.borrow() {
        return result;
    }

    debug!(
        server = %node.name,
        err = ?result.error,
        "Game Mode userspace node probe failed; retrying once"
    );
    let mut retry = probe_node_once(
        node,
        private_key,
        local_wg_ip,
        wg_port,
        target_ip,
        host,
        port,
        protocol,
        cancel_rx,
    )
    .await;
    retry.attempts = GAME_MAX_ATTEMPTS_PER_NODE;
    if retry.median_ms.is_some() || retry.error.is_some() {
        result = retry;
    } else {
        result.attempts = GAME_MAX_ATTEMPTS_PER_NODE;
    }
    result
}

/// Probes a single Proton Free node over userspace WireGuard with 1 automatic retry on failure.
#[allow(clippy::too_many_arguments)]
pub async fn probe_node_keepalive(
    node: &ServerNode,
    private_key: &[u8; 32],
    local_wg_ip: Ipv4Addr,
    wg_port: u16,
    target_ip: Ipv4Addr,
    host: &str,
    port: u16,
    cancel_rx: &mut watch::Receiver<bool>,
) -> NodeGameProbeResult {
    probe_node_for_protocol(
        node,
        private_key,
        local_wg_ip,
        wg_port,
        target_ip,
        host,
        port,
        GameProbeProtocol::HttpKeepAlive,
        cancel_rx,
    )
    .await
}

/// Runs the complete Game Mode benchmark sequentially:
/// 1. Resolves `target.probe_host` to IPv4 once upfront.
/// 2. Measures Direct (VPN OFF) RTT using the target's protocol.
/// 3. Uses Direct RTT to select adaptive candidate nodes (strict regional when Direct `< 120 ms`,
///    broad multi-country when Direct `>= 120 ms` or unreachable).
/// 4. Probes each selected Proton/WARP node sequentially via `boringtun`.
/// Runs a full Game Mode benchmark against a dynamic catalog entry from `game_catalog`.
pub async fn run_game_benchmark_entry<F>(
    target: &crate::game_catalog::GameServerTargetEntry,
    all_servers: &[ServerNode],
    user_location: Option<(f64, f64)>,
    config: &ClientConfig,
    warp_profile: Option<&WarpProfile>,
    cancel_rx: watch::Receiver<bool>,
    on_progress: F,
) -> Result<(), String>
where
    F: FnMut(GameBenchmarkProgress),
{
    run_game_benchmark_spec(
        &target.id,
        &target.probe_host,
        target.probe_port,
        target.protocol,
        target.latitude,
        target.longitude,
        all_servers,
        user_location,
        config,
        warp_profile,
        cancel_rx,
        on_progress,
    )
    .await
}

pub async fn run_game_benchmark<F>(
    target: &GameServerTarget,
    all_servers: &[ServerNode],
    user_location: Option<(f64, f64)>,
    config: &ClientConfig,
    warp_profile: Option<&WarpProfile>,
    cancel_rx: watch::Receiver<bool>,
    on_progress: F,
) -> Result<(), String>
where
    F: FnMut(GameBenchmarkProgress),
{
    run_game_benchmark_spec(
        target.id,
        target.probe_host,
        target.probe_port,
        target.protocol,
        target.latitude,
        target.longitude,
        all_servers,
        user_location,
        config,
        warp_profile,
        cancel_rx,
        on_progress,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_game_benchmark_spec<F>(
    target_id: &str,
    probe_host: &str,
    probe_port: u16,
    protocol: GameProbeProtocol,
    latitude: f64,
    longitude: f64,
    all_servers: &[ServerNode],
    user_location: Option<(f64, f64)>,
    config: &ClientConfig,
    warp_profile: Option<&WarpProfile>,
    mut cancel_rx: watch::Receiver<bool>,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(GameBenchmarkProgress),
{
    if *cancel_rx.borrow() {
        return Err("Đã hủy đo ping".to_owned());
    }

    let needs_proton_key = all_servers.iter().any(|s| !is_warp_server(s));
    let proton_private_key = if needs_proton_key {
        Some(decode_wg_key_32(&config.private_key)?)
    } else {
        None
    };
    let proton_wg_ip = parse_first_ipv4(&config.address);
    let proton_wg_port = parse_wg_port(&config.port);

    on_progress(GameBenchmarkProgress::ResolvingDns);
    let target_ip = resolve_ipv4_endpoint(probe_host, probe_port, &mut cancel_rx).await?;

    if *cancel_rx.borrow() {
        return Err("Đã hủy đo ping".to_owned());
    }

    info!(
        server_id = target_id,
        host = probe_host,
        %target_ip,
        pool_size = all_servers.len(),
        "Starting Game Mode benchmark"
    );

    on_progress(GameBenchmarkProgress::MeasuringDirect);
    let direct = match protocol {
        GameProbeProtocol::HttpKeepAlive => {
            measure_direct_http_keepalive(target_ip, probe_host, probe_port, &mut cancel_rx).await
        }
        GameProbeProtocol::MinecraftSlp => {
            measure_direct_minecraft_slp(target_ip, probe_host, probe_port, &mut cancel_rx).await
        }
    };
    if *cancel_rx.borrow() {
        return Err("Đã hủy đo ping".to_owned());
    }
    let direct_ms = direct.median_ms;
    on_progress(GameBenchmarkProgress::DirectComplete(direct));

    let candidates = select_game_probe_candidates_at(
        all_servers,
        latitude,
        longitude,
        user_location,
        direct_ms,
        GAME_MAX_CANDIDATES,
    );
    let total = candidates.len();
    for (idx, node) in candidates.iter().enumerate() {
        if *cancel_rx.borrow() {
            return Err("Đã hủy đo ping".to_owned());
        }
        on_progress(GameBenchmarkProgress::ProbingNode {
            index: idx,
            total,
            server_name: node.name.clone(),
        });

        let node_res = if is_warp_server(node) {
            if let Some(wp) = warp_profile {
                match decode_wg_key_32(&wp.private_key) {
                    Ok(warp_key) => {
                        probe_node_for_protocol(
                            node,
                            &warp_key,
                            parse_first_ipv4(&wp.address),
                            wp.endpoint_port.max(1),
                            target_ip,
                            probe_host,
                            probe_port,
                            protocol,
                            &mut cancel_rx,
                        )
                        .await
                    }
                    Err(e) => NodeGameProbeResult {
                        server: node.clone(),
                        handshake_ms: None,
                        samples_ms: Vec::new(),
                        median_ms: None,
                        jitter_ms: None,
                        error: Some(e),
                        attempts: 1,
                    },
                }
            } else {
                NodeGameProbeResult {
                    server: node.clone(),
                    handshake_ms: None,
                    samples_ms: Vec::new(),
                    median_ms: None,
                    jitter_ms: None,
                    error: Some("Chưa có cấu hình Cloudflare WARP".to_owned()),
                    attempts: 1,
                }
            }
        } else {
            let Some(ref key) = proton_private_key else {
                return Err("Chưa có khóa WireGuard Proton VPN.".to_owned());
            };
            probe_node_for_protocol(
                node,
                key,
                proton_wg_ip,
                proton_wg_port,
                target_ip,
                probe_host,
                probe_port,
                protocol,
                &mut cancel_rx,
            )
            .await
        };

        if *cancel_rx.borrow() {
            return Err("Đã hủy đo ping".to_owned());
        }

        if let Some(err) = &node_res.error {
            warn!(server = %node.name, error = %err, attempts = node_res.attempts, "Game Mode node probe failed");
        } else {
            info!(
                server = %node.name,
                median_ms = ?node_res.median_ms,
                jitter_ms = ?node_res.jitter_ms,
                "Game Mode node probe complete"
            );
        }

        on_progress(GameBenchmarkProgress::NodeComplete {
            index: idx,
            total,
            result: node_res,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use tokio::net::TcpListener;

    fn make_node(
        name: &str,
        country: &str,
        city: &str,
        entry_ip: &str,
        ping_ms: Option<f64>,
        load: Option<f64>,
    ) -> ServerNode {
        ServerNode {
            name: name.to_owned(),
            country: country.to_owned(),
            entry_country: country.to_owned(),
            city: city.to_owned(),
            load,
            status: 1,
            domain: format!("{}.protonvpn.net", name.to_ascii_lowercase()),
            entry_ip: entry_ip.to_owned(),
            exit_ip: entry_ip.to_owned(),
            x25519_public_key: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_owned(),
            active_physical_servers: 1,
            ping_target: entry_ip.to_owned(),
            ping_ms,
            latitude: None,
            longitude: None,
        }
    }

    fn make_probe_result(
        name: &str,
        country: &str,
        median_ms: Option<f64>,
        jitter_ms: Option<f64>,
        load: Option<f64>,
    ) -> NodeGameProbeResult {
        NodeGameProbeResult {
            server: make_node(name, country, "City", "198.51.100.1", Some(20.0), load),
            handshake_ms: median_ms.map(|_| 25.0),
            samples_ms: median_ms.map(|m| vec![m]).unwrap_or_default(),
            median_ms,
            jitter_ms,
            error: if median_ms.is_none() {
                Some("timeout".to_owned())
            } else {
                None
            },
            attempts: 1,
        }
    }

    #[test]
    fn test_game_catalog_integrity() {
        assert!(!GAME_CATALOG.is_empty());
        let valorant = find_game_profile("valorant").expect("valorant profile exists");
        assert_eq!(valorant.servers.len(), 13);
        assert_eq!(valorant.servers[0].id, "ap-hongkong");
        for srv in valorant.servers {
            assert_eq!(srv.probe_port, 80);
            assert_eq!(srv.protocol, GameProbeProtocol::HttpKeepAlive);
        }

        let minecraft = find_game_profile("minecraft").expect("minecraft profile exists");
        assert!(!minecraft.servers.is_empty());
        let hypixel = find_game_server("minecraft", "mc-hypixel").expect("hypixel target exists");
        assert_eq!(hypixel.probe_host, "mc.hypixel.net");
        assert_eq!(hypixel.probe_port, 25565);
        assert_eq!(hypixel.protocol, GameProbeProtocol::MinecraftSlp);

        let roblox = find_game_profile("roblox").expect("roblox profile exists");
        assert_eq!(roblox.servers.len(), 12);
        assert_eq!(roblox.servers[0].id, "rb-singapore");
        for srv in roblox.servers {
            assert_eq!(srv.probe_port, 80);
            assert_eq!(srv.protocol, GameProbeProtocol::HttpKeepAlive);
        }

        let mut seen_games = HashSet::new();
        for game in GAME_CATALOG {
            assert!(seen_games.insert(game.id), "duplicate game id {}", game.id);
            let mut seen_servers = HashSet::new();
            for srv in game.servers {
                assert!(
                    seen_servers.insert(srv.id),
                    "duplicate server id {} in {}",
                    srv.id,
                    game.id
                );
                assert!(!srv.probe_host.trim().is_empty());
                assert!(srv.probe_port > 0);
                assert!(srv.latitude.is_finite() && (-90.0..=90.0).contains(&srv.latitude));
                assert!(srv.longitude.is_finite() && (-180.0..=180.0).contains(&srv.longitude));
            }
        }
        assert!(find_game_server("valorant", "ap-singapore").is_some());
        assert!(find_game_server("valorant", "nonexistent").is_none());
    }

    #[test]
    fn test_default_region_for_location() {
        assert_eq!(default_region_for_location(Some("VN"), None), GameRegionGroup::Asia);
        assert_eq!(default_region_for_location(Some("jp"), None), GameRegionGroup::Asia);
        assert_eq!(default_region_for_location(Some("AU"), None), GameRegionGroup::Asia);
        assert_eq!(default_region_for_location(Some("DE"), None), GameRegionGroup::Europe);
        assert_eq!(default_region_for_location(Some("nl"), None), GameRegionGroup::Europe);
        assert_eq!(default_region_for_location(Some("GB"), None), GameRegionGroup::Europe);
        assert_eq!(default_region_for_location(Some("US"), None), GameRegionGroup::Americas);
        assert_eq!(default_region_for_location(Some("CA"), None), GameRegionGroup::Americas);
        assert_eq!(default_region_for_location(Some("BR"), None), GameRegionGroup::Americas);

        // Unknown/missing country falls back to nearest VALORANT server by coordinates.
        assert_eq!(
            default_region_for_location(Some("XX"), Some((35.68, 139.69))),
            GameRegionGroup::Asia
        );
        assert_eq!(
            default_region_for_location(None, Some((48.86, 2.35))),
            GameRegionGroup::Europe
        );
        assert_eq!(
            default_region_for_location(None, Some((40.71, -74.01))),
            GameRegionGroup::Americas
        );
        assert_eq!(default_region_for_location(None, None), GameRegionGroup::Asia);
    }

    #[test]
    fn test_select_game_probe_candidates_corridor_aware() {
        let mut servers = vec![
            // SG Singapore: 3 nodes, 2 sharing same IP
            make_node("SG#1", "SG", "Singapore", "10.0.1.1", Some(20.0), Some(10.0)),
            make_node("SG#2", "SG", "Singapore", "10.0.1.1", Some(20.0), Some(15.0)),
            make_node("SG#3", "SG", "Singapore", "10.0.1.2", Some(22.0), Some(20.0)),
            make_node("SG#4", "SG", "Singapore", "10.0.1.3", Some(24.0), Some(25.0)),
            // JP Tokyo & Osaka
            make_node("JP#1", "JP", "Tokyo", "10.0.2.1", Some(45.0), Some(20.0)),
            make_node("JP#2", "JP", "Tokyo", "10.0.2.2", Some(48.0), Some(25.0)),
            make_node("JP#3", "JP", "Osaka", "10.0.2.3", Some(50.0), Some(10.0)),
            // Distant countries
            make_node("US#1", "US", "Seattle", "10.0.3.1", Some(150.0), Some(10.0)),
            make_node("CA#1", "CA", "Calgary", "10.0.4.1", Some(160.0), Some(10.0)),
            make_node("NL#1", "NL", "Amsterdam", "10.0.5.1", Some(180.0), Some(10.0)),
            make_node("RO#1", "RO", "Bucharest", "10.0.6.1", Some(190.0), Some(10.0)),
            make_node("PL#1", "PL", "Warsaw", "10.0.7.1", Some(200.0), Some(10.0)),
        ];
        // Give US Seattle explicit city coords so trans-Pacific routing math is realistic.
        for s in &mut servers {
            if s.name == "US#1" {
                s.latitude = Some(47.61);
                s.longitude = Some(-122.33);
            }
        }
        // Unusable node missing entry_ip or key must be skipped.
        let mut bad_ip = make_node("BAD-IP", "SG", "Singapore", "", Some(5.0), Some(0.0));
        bad_ip.entry_ip.clear();
        servers.push(bad_ip);
        let mut bad_key = make_node("BAD-KEY", "SG", "Singapore", "10.0.1.9", Some(5.0), Some(0.0));
        bad_key.x25519_public_key.clear();
        servers.push(bad_key);

        let vn_user = Some((21.03, 105.85));

        // 1. Low direct (40 ms) VN -> Hong Kong: strict mode prunes US/CA/EU, keeps SG + JP only.
        let hk = find_game_server("valorant", "ap-hongkong").unwrap();
        let selected_hk =
            select_game_probe_candidates(&servers, hk, vn_user, Some(40.0), GAME_MAX_CANDIDATES);
        let hk_names: Vec<&str> = selected_hk.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(hk_names.len(), 6);
        for expected in ["SG#1", "SG#3", "SG#4", "JP#1", "JP#2", "JP#3"] {
            assert!(hk_names.contains(&expected), "missing Asian node {expected}");
        }
        assert!(!hk_names.contains(&"SG#2"), "duplicate entry_ip must be deduped");
        for excluded in ["US#1", "CA#1", "NL#1", "RO#1", "PL#1", "BAD-IP", "BAD-KEY"] {
            assert!(
                !hk_names.contains(&excluded),
                "high-ping/off-corridor/unusable node {excluded} must be pruned for HK"
            );
        }

        // 1b. Ultra-low direct (30 ms) VN -> Hong Kong with 9 SG nodes (53 ms) + 4 JP nodes (82-90 ms):
        //     must include JP nodes balanced alongside SG, while still pruning US/CA/EU.
        let mut ultra_servers = Vec::new();
        for idx in 1..=9 {
            ultra_servers.push(make_node(
                &format!("SG-REAL#{idx}"),
                "SG",
                "Singapore",
                &format!("10.1.1.{idx}"),
                Some(53.0),
                Some(60.0 + idx as f64),
            ));
        }
        for idx in 1..=4 {
            ultra_servers.push(make_node(
                &format!("JP-REAL#{idx}"),
                "JP",
                "Tokyo",
                &format!("10.1.2.{idx}"),
                Some(82.0 + idx as f64 * 2.0),
                Some(40.0 + idx as f64),
            ));
        }
        ultra_servers.push(make_node("US-FAR", "US", "Seattle", "10.1.3.1", Some(165.0), Some(10.0)));
        ultra_servers.push(make_node("CA-FAR", "CA", "Montreal", "10.1.4.1", Some(190.0), Some(10.0)));
        ultra_servers.push(make_node("NL-FAR", "NL", "Amsterdam", "10.1.5.1", Some(210.0), Some(10.0)));
        let selected_ultra = select_game_probe_candidates(
            &ultra_servers,
            hk,
            vn_user,
            Some(30.0),
            GAME_MAX_CANDIDATES,
        );
        assert_eq!(selected_ultra.len(), GAME_MAX_CANDIDATES);
        let ultra_sg = selected_ultra.iter().filter(|s| s.country == "SG").count();
        let ultra_jp = selected_ultra.iter().filter(|s| s.country == "JP").count();
        assert!(ultra_sg >= 5 && ultra_jp >= 4, "expected balanced SG+JP, got SG={ultra_sg}, JP={ultra_jp}");
        assert!(selected_ultra.iter().all(|s| s.country == "SG" || s.country == "JP"));

        // 1c. When a WARP node is present alongside Proton nodes, WARP is preserved in the final list.
        let mut with_warp = ultra_servers.clone();
        let warp_node = ServerNode {
            name: "Cloudflare WARP (HKG)".to_owned(),
            country: "HK".to_owned(),
            entry_country: "HK".to_owned(),
            city: "Hong Kong".to_owned(),
            domain: crate::warp::WARP_SERVER_DOMAIN.to_owned(),
            entry_ip: "162.159.192.5".to_owned(),
            exit_ip: "162.159.192.5".to_owned(),
            x25519_public_key: crate::warp::WARP_DEFAULT_PEER_PUBKEY.to_owned(),
            ping_ms: Some(32.0),
            latitude: Some(22.32),
            longitude: Some(114.17),
            ..ServerNode::default()
        };
        with_warp.push(warp_node);
        let selected_with_warp =
            select_game_probe_candidates(&with_warp, hk, vn_user, Some(30.0), GAME_MAX_CANDIDATES);
        assert_eq!(selected_with_warp.len(), GAME_MAX_CANDIDATES);
        assert!(
            selected_with_warp.iter().any(is_warp_server),
            "WARP node must be kept in Game Mode candidates"
        );

        // 2. Low direct (35 ms) VN -> Singapore: prioritizes SG primary + up to 2 JP backups, zero US/CA/EU.
        let sg_target = find_game_server("valorant", "ap-singapore").unwrap();
        let selected_sg = select_game_probe_candidates(
            &servers,
            sg_target,
            vn_user,
            Some(35.0),
            GAME_MAX_CANDIDATES,
        );
        let sg_names: Vec<&str> = selected_sg.iter().map(|s| s.name.as_str()).collect();
        assert!(sg_names.len() <= 5);
        for expected in ["SG#1", "SG#3", "SG#4"] {
            assert!(sg_names.contains(&expected), "missing SG primary {expected}");
        }
        let jp_count = selected_sg.iter().filter(|s| s.country == "JP").count();
        assert!(jp_count <= SECONDARY_BACKUP_CAP);
        assert!(selected_sg
            .iter()
            .all(|s| s.country == "SG" || s.country == "JP"));

        // 3. High direct (205 ms) VN -> Hypixel with many US cities: Broad mode tests ALL qualifying
        //    countries round-robin (SG, JP, CA, US, NL, RO, PL) without US multi-city crowding out SG/JP.
        let mut broad_servers = servers.clone();
        for (idx, city) in ["Los Angeles", "Dallas", "Chicago", "New York", "Miami"]
            .into_iter()
            .enumerate()
        {
            broad_servers.push(make_node(
                &format!("US#{}", idx + 2),
                "US",
                city,
                &format!("10.0.3.{}", idx + 2),
                Some(155.0 + idx as f64),
                Some(15.0),
            ));
        }
        let hypixel = find_game_server("minecraft", "mc-hypixel").unwrap();
        let selected_hyp = select_game_probe_candidates(
            &broad_servers,
            hypixel,
            vn_user,
            Some(205.0),
            GAME_MAX_CANDIDATES,
        );
        let hyp_countries: HashSet<&str> =
            selected_hyp.iter().map(|s| s.country.as_str()).collect();
        assert_eq!(selected_hyp.len(), GAME_MAX_CANDIDATES);
        for required_country in ["SG", "JP", "CA", "US", "NL", "RO", "PL"] {
            assert!(
                hyp_countries.contains(required_country),
                "Broad mode must probe country {required_country} when direct=205ms"
            );
        }

        // 4. High direct (190 ms) VN -> US West (Oregon): Broad mode includes near-user + US + other countries.
        let oregon = find_game_server("valorant", "na-oregon").unwrap();
        let selected_or = select_game_probe_candidates(
            &servers,
            oregon,
            vn_user,
            Some(190.0),
            GAME_MAX_CANDIDATES,
        );
        let or_names: Vec<&str> = selected_or.iter().map(|s| s.name.as_str()).collect();
        assert!(or_names.contains(&"US#1"));
        assert!(or_names.contains(&"JP#1"));
        assert!(or_names.contains(&"SG#1"));

        // 5. Low direct (25 ms) EU -> Frankfurt (without measured ping_ms): geo fallback picks EU nodes only.
        let mut eu_servers = servers.clone();
        for s in &mut eu_servers {
            s.ping_ms = None;
        }
        let frankfurt = find_game_server("valorant", "eu-frankfurt").unwrap();
        let eu_user = Some((50.11, 8.68));
        let selected_eu = select_game_probe_candidates(
            &eu_servers,
            frankfurt,
            eu_user,
            Some(25.0),
            GAME_MAX_CANDIDATES,
        );
        let eu_names: Vec<&str> = selected_eu.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(eu_names.len(), 3);
        for expected in ["NL#1", "RO#1", "PL#1"] {
            assert!(eu_names.contains(&expected), "missing EU node {expected}");
        }
    }

    #[test]
    fn test_compute_recommendation_thresholds_and_tiebreakers() {
        let direct_40 = DirectProbeResult {
            samples_ms: vec![40.0, 40.0, 40.0],
            median_ms: Some(40.0),
            jitter_ms: Some(0.5),
            error: None,
        };

        // 37.5ms saves 2.5ms (>= 2.0ms) -> UseVpn; tie on 37.5ms breaks by lower jitter (1.0 < 4.0)
        let nodes = vec![
            make_probe_result("N1", "SG", Some(37.5), Some(4.0), Some(10.0)),
            make_probe_result("N2", "JP", Some(37.5), Some(1.0), Some(50.0)),
        ];
        match compute_recommendation(&direct_40, &nodes) {
            GameRecommendation::UseVpn {
                node_index,
                ping_ms,
                delta_ms,
            } => {
                assert_eq!(node_index, 1);
                assert!((ping_ms - 37.5).abs() < 1e-6);
                assert!((delta_ms - 2.5).abs() < 1e-6);
            }
            other => panic!("expected UseVpn, got {other:?}"),
        }

        // 38.5ms saves only 1.5ms (< 2.0ms) -> KeepDirect
        let marginal = vec![make_probe_result("N1", "SG", Some(38.5), Some(0.5), Some(10.0))];
        assert!(matches!(
            compute_recommendation(&direct_40, &marginal),
            GameRecommendation::KeepDirect { .. }
        ));

        // Direct failed, VPN succeeded -> UseVpn
        let direct_fail = DirectProbeResult {
            error: Some("timeout".to_owned()),
            ..Default::default()
        };
        assert!(matches!(
            compute_recommendation(&direct_fail, &marginal),
            GameRecommendation::UseVpn { node_index: 0, .. }
        ));

        // All failed -> NoReachablePath
        let vpn_fail = vec![make_probe_result("N1", "SG", None, None, Some(10.0))];
        assert_eq!(
            compute_recommendation(&direct_fail, &vpn_fail),
            GameRecommendation::NoReachablePath
        );
    }

    #[test]
    fn test_ipv4_tcp_checksum_and_payload_length_parsing() {
        let src = Ipv4Addr::new(10, 2, 0, 2);
        let dst = Ipv4Addr::new(35, 71, 107, 129);
        let payload = b"HEAD / HTTP/1.1\r\nHost: example.com\r\n\r\n";
        let pkt = build_ipv4_tcp_payload_packet(
            src, dst, 45123, 80, 1000, 2000, 0x18, 42, payload,
        );

        assert_eq!(internet_checksum(&pkt[0..20]), 0);

        let tcp_len = 20 + payload.len();
        let mut pseudo = Vec::with_capacity(12 + tcp_len);
        pseudo.extend_from_slice(&src.octets());
        pseudo.extend_from_slice(&dst.octets());
        pseudo.push(0);
        pseudo.push(6);
        pseudo.extend_from_slice(&(tcp_len as u16).to_be_bytes());
        pseudo.extend_from_slice(&pkt[20..]);
        assert_eq!(internet_checksum(&pseudo), 0);

        // Append trailing Ethernet/tunnel padding and verify parser trims to IP Total Length
        let mut padded = pkt.clone();
        padded.extend_from_slice(&[0u8; 12]);
        let seg = parse_ipv4_tcp_segment(&padded, src, dst).expect("valid IPv4/TCP segment");
        assert_eq!(seg.sport, 45123);
        assert_eq!(seg.dport, 80);
        assert_eq!(seg.payload, payload);
    }

    #[tokio::test]
    async fn test_measure_direct_http_keepalive_against_local_mock() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local listener");
        let port = listener.local_addr().expect("local addr").port();

        let server_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept client");
            let mut buf = [0u8; 1024];
            let mut req_count = 0usize;
            while req_count < KEEP_ALIVE_REQUEST_COUNT {
                let n = sock.read(&mut buf).await.expect("read request");
                if n == 0 {
                    break;
                }
                req_count += 1;
                sock.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n")
                    .await
                    .expect("write response");
            }
            req_count
        });

        let (_tx, mut rx) = watch::channel(false);
        let result =
            measure_direct_http_keepalive(Ipv4Addr::LOCALHOST, "127.0.0.1", port, &mut rx).await;

        assert_eq!(result.error, None);
        assert_eq!(result.samples_ms.len(), 3);
        assert!(result.median_ms.is_some());
        assert!(result.jitter_ms.is_some());
        assert_eq!(server_task.await.expect("server task"), KEEP_ALIVE_REQUEST_COUNT);
    }

    #[tokio::test]
    async fn test_run_game_benchmark_honors_precancelled_token() {
        let (tx, rx) = watch::channel(true);
        drop(tx);
        let target = &VALORANT_SERVERS[0];
        let mut cfg = ClientConfig::default();
        cfg.private_key = STANDARD.encode([7u8; 32]);
        let res = run_game_benchmark(target, &[], None, &cfg, None, rx, |_| {}).await;
        assert!(res.is_err());
    }

    #[test]
    fn test_mc_varint_and_slp_framing() {
        for v in [0u32, 1, 127, 128, 765, 16003, 123_456] {
            let enc = encode_mc_varint(v);
            let (dec, used) = decode_mc_varint(&enc).unwrap().unwrap();
            assert_eq!(dec, v as usize);
            assert_eq!(used, enc.len());
        }
        assert!(decode_mc_varint(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]).is_err());

        let hs = build_mc_handshake_and_status("mc.hypixel.net", 25565);
        let mut cursor = hs;
        let hs_pkt = take_mc_packet(&mut cursor).unwrap().unwrap();
        assert_eq!(hs_pkt[0], 0x00);
        let status_pkt = take_mc_packet(&mut cursor).unwrap().unwrap();
        assert_eq!(status_pkt, vec![0x00]);
        assert!(cursor.is_empty());

        let payload = 0x0123_4567_89AB_CDEFu64;
        let ping_bytes = build_mc_ping_packet(payload);
        let mut ping_buf = ping_bytes.to_vec();
        let pong_pkt = take_mc_packet(&mut ping_buf).unwrap().unwrap();
        assert!(is_matching_mc_pong(&pong_pkt, payload));
        assert!(!is_matching_mc_pong(&pong_pkt, payload + 1));
    }

    #[test]
    fn test_tcp_reassembler_handles_duplicates_and_out_of_order() {
        let mut r = TcpReassembler::new(100);
        assert!(!r.push_segment(105, b"world")); // out-of-order buffered
        assert!(r.stream.is_empty());
        assert!(r.push_segment(100, b"hello")); // bridges gap
        assert_eq!(r.next_seq, 110);
        assert_eq!(&r.stream, b"helloworld");

        // Full duplicate is ignored
        assert!(!r.push_segment(100, b"hello"));
        assert_eq!(r.next_seq, 110);

        // Partial overlap at wrap-around boundary
        let mut rw = TcpReassembler::new(u32::MAX - 2);
        assert!(rw.push_segment(u32::MAX - 2, b"abcd"));
        assert_eq!(rw.next_seq, 1);
        assert!(rw.push_segment(u32::MAX, b"cdXYZ"));
        assert_eq!(rw.next_seq, 4);
        assert_eq!(&rw.stream, b"abcdXYZ");
    }

    #[tokio::test]
    async fn test_measure_direct_minecraft_slp_against_local_mock() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local mc listener");
        let port = listener.local_addr().expect("local addr").port();

        let server_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept mc client");
            let mut incoming = Vec::new();
            let mut tmp = [0u8; 512];

            // Read Handshake + Status Request
            let mut got_hs = false;
            let mut got_status = false;
            loop {
                while let Ok(Some(pkt)) = take_mc_packet(&mut incoming) {
                    if !got_hs {
                        assert_eq!(pkt[0], 0x00);
                        got_hs = true;
                    } else {
                        assert_eq!(pkt, vec![0x00]);
                        got_status = true;
                        break;
                    }
                }
                if got_status {
                    break;
                }
                let n = sock.read(&mut tmp).await.expect("read hs/status");
                assert!(n > 0);
                incoming.extend_from_slice(&tmp[..n]);
            }

            // Send ~12 KB multi-chunk Status Response (id=0x00 + JSON string)
            let json = format!("{{\"desc\":\"{}\"}}", "x".repeat(12_000));
            let mut status_body = Vec::new();
            status_body.push(0x00);
            status_body.extend_from_slice(&encode_mc_varint(json.len() as u32));
            status_body.extend_from_slice(json.as_bytes());
            let mut frame = encode_mc_varint(status_body.len() as u32);
            frame.extend_from_slice(&status_body);
            for chunk in frame.chunks(1400) {
                sock.write_all(chunk).await.expect("write status chunk");
            }

            // Echo 3 Ping/Pong packets sequentially
            let mut pongs = 0usize;
            while pongs < MC_PING_SAMPLE_COUNT {
                if let Ok(Some(pkt)) = take_mc_packet(&mut incoming) {
                    assert_eq!(pkt.len(), 9);
                    assert_eq!(pkt[0], 0x01);
                    let mut pong = encode_mc_varint(pkt.len() as u32);
                    pong.extend_from_slice(&pkt);
                    sock.write_all(&pong).await.expect("write pong");
                    pongs += 1;
                    continue;
                }
                let n = sock.read(&mut tmp).await.expect("read ping");
                if n == 0 {
                    break;
                }
                incoming.extend_from_slice(&tmp[..n]);
            }
            pongs
        });

        let (_tx, mut rx) = watch::channel(false);
        let result =
            measure_direct_minecraft_slp(Ipv4Addr::LOCALHOST, "mc.hypixel.net", port, &mut rx)
                .await;

        assert_eq!(result.error, None);
        assert_eq!(result.samples_ms.len(), MC_PING_SAMPLE_COUNT);
        assert!(result.median_ms.is_some());
        assert!(result.jitter_ms.is_some());
        assert_eq!(
            server_task.await.expect("mc server task"),
            MC_PING_SAMPLE_COUNT
        );
    }
}
