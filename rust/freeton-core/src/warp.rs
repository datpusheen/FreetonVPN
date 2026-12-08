use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use boringtun::x25519::{PublicKey, StaticSecret};
use rand::RngExt as _;
use serde::{Deserialize, Serialize};
use tokio::net::lookup_host;
use tracing::{debug, warn};

use crate::api::ServerNode;
use crate::game_mode::{parse_first_ipv4, probe_http_get_via_tunnel};
use crate::storage::{CredentialStore, StorageError, KEYRING_SERVICE_WG};
use crate::wg::{validate_address_list, validate_dns_list, validate_wg_key};

/// Windows Credential Manager username key storing the active Cloudflare WARP profile.
pub const KEYRING_ACCOUNT_WARP_PROFILE: &str = "warp_profile";

/// Cloudflare WARP client registration endpoint (`wgcf`-compatible v0a API).
pub const WARP_API_REG_URL: &str = "https://api.cloudflareclient.com/v0a2158/reg";

/// Default Cloudflare WARP Anycast endpoint hostname.
pub const WARP_DEFAULT_ENDPOINT_HOST: &str = "engage.cloudflareclient.com";

/// Default Cloudflare WARP Anycast IPv4 endpoint when hostname resolution is skipped/unavailable.
pub const WARP_DEFAULT_ENDPOINT_IP: &str = "162.159.192.1";

/// Default Cloudflare WARP WireGuard UDP port.
pub const WARP_DEFAULT_PORT: u16 = 2408;

/// Default Cloudflare WARP WireGuard interface IPv4 CIDR.
pub const WARP_DEFAULT_ADDRESS: &str = "172.16.0.2/32";

/// Default Cloudflare WARP DNS resolvers.
pub const WARP_DEFAULT_DNS: &str = "1.1.1.1, 1.0.0.1";

/// Recommended WireGuard MTU for Cloudflare WARP tunnels.
pub const WARP_DEFAULT_MTU: u16 = 1280;

/// Cloudflare WARP production WireGuard peer public key.
pub const WARP_DEFAULT_PEER_PUBKEY: &str = "bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=";

/// Canonical domain marker identifying the synthetic Cloudflare WARP `ServerNode`.
pub const WARP_SERVER_DOMAIN: &str = "engage.cloudflareclient.com";

fn default_warp_mtu() -> u16 {
    WARP_DEFAULT_MTU
}

fn default_warp_port() -> u16 {
    WARP_DEFAULT_PORT
}

/// Persistent Cloudflare WARP WireGuard profile stored in Windows Credential Manager.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpProfile {
    pub private_key: String,
    pub peer_public_key: String,
    pub address: String,
    pub dns: String,
    pub endpoint_ip: String,
    #[serde(default = "default_warp_port")]
    pub endpoint_port: u16,
    #[serde(default = "default_warp_mtu")]
    pub mtu: u16,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub account_type: String,
    #[serde(default)]
    pub colo: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub latitude: Option<f64>,
    #[serde(default)]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub ping_ms: Option<f64>,
}

impl WarpProfile {
    /// Returns `true` when this profile uses a Cloudflare WARP+ / Unlimited / Team tier.
    pub fn is_warp_plus(&self) -> bool {
        matches!(
            self.account_type.trim().to_ascii_lowercase().as_str(),
            "plus" | "unlimited" | "team" | "warp+"
        )
    }

    /// Returns the display brand string (`"Cloudflare WARP+"` or `"Cloudflare WARP"`).
    pub fn display_brand(&self) -> &'static str {
        if self.is_warp_plus() {
            "Cloudflare WARP+"
        } else {
            "Cloudflare WARP"
        }
    }

    /// Converts this WARP profile into a first-class `ServerNode` usable by the server list,
    /// 3D Globe, Win32 WireGuardNT connect path, and Game Mode benchmarks.
    pub fn to_server_node(&self) -> ServerNode {
        let brand = self.display_brand();
        let label = match self.colo.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
            Some(colo) => format!("{brand} ({colo})"),
            None => brand.to_owned(),
        };
        let country = self
            .country
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .unwrap_or("US")
            .to_ascii_uppercase();
        let city = self
            .city
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .unwrap_or("Anycast")
            .to_owned();

        ServerNode {
            name: label,
            country: country.clone(),
            entry_country: country,
            city,
            load: None,
            status: 1,
            domain: WARP_SERVER_DOMAIN.to_owned(),
            entry_ip: self.endpoint_ip.clone(),
            exit_ip: self.endpoint_ip.clone(),
            x25519_public_key: self.peer_public_key.clone(),
            active_physical_servers: 1,
            ping_target: self.endpoint_ip.clone(),
            ping_ms: self.ping_ms,
            latitude: self.latitude,
            longitude: self.longitude,
        }
    }
}

/// Returns `true` when `server` represents the Cloudflare WARP provider node.
pub fn is_warp_server(server: &ServerNode) -> bool {
    server.domain.eq_ignore_ascii_case(WARP_SERVER_DOMAIN)
        || server.name.starts_with("Cloudflare WARP")
}

/// Returns `true` when `server` represents a Cloudflare WARP+ (Argo Smart Routing) node.
pub fn is_warp_plus_server(server: &ServerNode) -> bool {
    is_warp_server(server) && server.name.starts_with("Cloudflare WARP+")
}

/// Loads the persisted `WarpProfile` from Windows Credential Manager, if configured.
pub fn load_warp_profile(store: &dyn CredentialStore) -> Result<Option<WarpProfile>, StorageError> {
    let Some(raw) = store.get_password(KEYRING_SERVICE_WG, KEYRING_ACCOUNT_WARP_PROFILE)? else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let profile = serde_json::from_str::<WarpProfile>(trimmed)?;
    Ok(Some(profile))
}

/// Saves `profile` into Windows Credential Manager under `KEYRING_SERVICE_WG` (`warp_profile`).
pub fn save_warp_profile(
    store: &dyn CredentialStore,
    profile: &WarpProfile,
) -> Result<(), StorageError> {
    let serialized = serde_json::to_string(profile)?;
    store.set_password(KEYRING_SERVICE_WG, KEYRING_ACCOUNT_WARP_PROFILE, &serialized)
}

/// Deletes the saved Cloudflare WARP profile from Windows Credential Manager.
pub fn delete_warp_profile(store: &dyn CredentialStore) -> Result<(), StorageError> {
    store.delete_password(KEYRING_SERVICE_WG, KEYRING_ACCOUNT_WARP_PROFILE)
}

fn format_utc_iso8601(now: SystemTime) -> String {
    let dur = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let total_secs = dur.as_secs() as i64;
    let millis = dur.subsec_millis();
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    // Howard Hinnant's civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn keep_ipv4_cidrs(raw: &str) -> String {
    let ipv4_only: Vec<&str> = raw
        .split(',')
        .map(str::trim)
        .filter(|tok| {
            let ip_part = tok.split('/').next().unwrap_or("");
            ip_part.parse::<Ipv4Addr>().is_ok()
        })
        .collect();
    if ipv4_only.is_empty() {
        raw.trim().to_owned()
    } else {
        ipv4_only.join(", ")
    }
}

/// Parsed fields from `http(s)://.../cdn-cgi/trace`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WarpTraceInfo {
    pub colo: Option<String>,
    pub loc: Option<String>,
    pub warp_mode: Option<String>,
    pub rtt_ms: Option<f64>,
}

/// Parses key=value lines returned by Cloudflare's `/cdn-cgi/trace` endpoint.
pub fn parse_cloudflare_trace(body: &str) -> WarpTraceInfo {
    let mut info = WarpTraceInfo::default();
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let val = v.trim();
            if val.is_empty() {
                continue;
            }
            match k.trim() {
                "colo" => info.colo = Some(val.to_ascii_uppercase()),
                "loc" => info.loc = Some(val.to_ascii_uppercase()),
                "warp" => info.warp_mode = Some(val.to_ascii_lowercase()),
                _ => {}
            }
        }
    }
    info
}

/// Maps common 3-letter Cloudflare IATA `colo` codes to `(ISO-2 country, city, latitude, longitude)`.
pub fn lookup_cloudflare_colo(colo: &str) -> Option<(&'static str, &'static str, f64, f64)> {
    match colo.trim().to_ascii_uppercase().as_str() {
        // Asia-Pacific & Vietnam
        "HKG" => Some(("HK", "Hong Kong", 22.32, 114.17)),
        "SIN" => Some(("SG", "Singapore", 1.35, 103.82)),
        "SGN" => Some(("VN", "Ho Chi Minh City", 10.82, 106.63)),
        "HAN" => Some(("VN", "Hanoi", 21.03, 105.85)),
        "DAD" => Some(("VN", "Da Nang", 16.05, 108.20)),
        "NRT" | "HND" => Some(("JP", "Tokyo", 35.68, 139.69)),
        "KIX" => Some(("JP", "Osaka", 34.69, 135.50)),
        "FUK" => Some(("JP", "Fukuoka", 33.59, 130.40)),
        "OKA" => Some(("JP", "Naha", 26.21, 127.68)),
        "ICN" => Some(("KR", "Seoul", 37.57, 126.98)),
        "TPE" => Some(("TW", "Taipei", 25.03, 121.57)),
        "KHH" => Some(("TW", "Kaohsiung", 22.63, 120.30)),
        "BKK" => Some(("TH", "Bangkok", 13.76, 100.50)),
        "CNX" => Some(("TH", "Chiang Mai", 18.79, 98.98)),
        "KUL" | "JHB" => Some(("MY", "Kuala Lumpur", 3.14, 101.69)),
        "MNL" | "CEB" => Some(("PH", "Manila", 14.60, 120.98)),
        "CGK" | "DPS" => Some(("ID", "Jakarta", -6.21, 106.85)),
        "PNH" => Some(("KH", "Phnom Penh", 11.56, 104.92)),
        "BOM" => Some(("IN", "Mumbai", 19.08, 72.88)),
        "DEL" => Some(("IN", "New Delhi", 28.61, 77.21)),
        "MAA" => Some(("IN", "Chennai", 13.08, 80.27)),
        "BLR" => Some(("IN", "Bengaluru", 12.97, 77.59)),
        "SYD" => Some(("AU", "Sydney", -33.87, 151.21)),
        "MEL" => Some(("AU", "Melbourne", -37.81, 144.96)),
        "AKL" => Some(("NZ", "Auckland", -36.85, 174.76)),
        // Europe
        "FRA" => Some(("DE", "Frankfurt", 50.11, 8.68)),
        "MUC" => Some(("DE", "Munich", 48.14, 11.58)),
        "AMS" => Some(("NL", "Amsterdam", 52.37, 4.90)),
        "LHR" | "LGW" => Some(("GB", "London", 51.51, -0.13)),
        "MAN" => Some(("GB", "Manchester", 53.48, -2.24)),
        "CDG" => Some(("FR", "Paris", 48.86, 2.35)),
        "MRS" => Some(("FR", "Marseille", 43.30, 5.37)),
        "ZRH" => Some(("CH", "Zurich", 47.37, 8.54)),
        "WAW" => Some(("PL", "Warsaw", 52.23, 21.01)),
        "OTP" => Some(("RO", "Bucharest", 44.43, 26.10)),
        "ARN" => Some(("SE", "Stockholm", 59.33, 18.07)),
        "OSL" => Some(("NO", "Oslo", 59.91, 10.75)),
        "HEL" => Some(("FI", "Helsinki", 60.17, 24.94)),
        "CPH" => Some(("DK", "Copenhagen", 55.68, 12.57)),
        "MIL" | "MXP" => Some(("IT", "Milan", 45.46, 9.19)),
        "MAD" => Some(("ES", "Madrid", 40.42, -3.70)),
        "VIE" => Some(("AT", "Vienna", 48.21, 16.37)),
        "PRG" => Some(("CZ", "Prague", 50.08, 14.44)),
        "DUB" => Some(("IE", "Dublin", 53.35, -6.26)),
        "LIS" => Some(("PT", "Lisbon", 38.72, -9.14)),
        // Americas
        "LAX" => Some(("US", "Los Angeles", 34.05, -118.24)),
        "SJC" | "SFO" => Some(("US", "San Jose", 37.34, -121.89)),
        "SEA" => Some(("US", "Seattle", 47.61, -122.33)),
        "PDX" => Some(("US", "Portland", 45.52, -122.68)),
        "ORD" => Some(("US", "Chicago", 41.88, -87.63)),
        "DFW" => Some(("US", "Dallas", 32.78, -96.80)),
        "IAH" => Some(("US", "Houston", 29.76, -95.37)),
        "IAD" => Some(("US", "Ashburn", 39.04, -77.49)),
        "EWR" | "JFK" => Some(("US", "Newark", 40.74, -74.17)),
        "MIA" => Some(("US", "Miami", 25.76, -80.19)),
        "ATL" => Some(("US", "Atlanta", 33.75, -84.39)),
        "YYZ" => Some(("CA", "Toronto", 43.65, -79.38)),
        "YUL" => Some(("CA", "Montreal", 45.50, -73.57)),
        "YVR" => Some(("CA", "Vancouver", 49.28, -123.12)),
        "GRU" => Some(("BR", "Sao Paulo", -23.55, -46.63)),
        _ => None,
    }
}

/// Registers a fresh Cloudflare WARP profile natively via `api.cloudflareclient.com` (same flow
/// as `wgcf register` + `wgcf generate`) and returns the ready-to-connect `WarpProfile`.
pub async fn register_warp_profile() -> Result<WarpProfile, String> {
    let raw_secret: [u8; 32] = rand::rng().random();
    let secret = StaticSecret::from(raw_secret);
    let public = PublicKey::from(&secret);
    let private_key_b64 = STANDARD.encode(secret.to_bytes());
    let public_key_b64 = STANDARD.encode(public.as_bytes());

    let tos = format_utc_iso8601(SystemTime::now());
    let payload = serde_json::json!({
        "key": public_key_b64,
        "install_id": "",
        "fcm_token": "",
        "tos": tos,
        "type": "Android",
        "model": "PC",
        "locale": "en_US",
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("Không khởi tạo được HTTP client WARP: {e}"))?;

    let resp = client
        .post(WARP_API_REG_URL)
        .header("Content-Type", "application/json; charset=UTF-8")
        .header("User-Agent", "okhttp/3.12.1")
        .header("CF-Client-Version", "a-6.10-2158")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Không kết nối được Cloudflare WARP API: {e}"))?;

    let status = resp.status();
    let body_text = resp
        .text()
        .await
        .map_err(|e| format!("Lỗi đọc phản hồi Cloudflare WARP API: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Cloudflare WARP API trả lỗi HTTP {}: {}",
            status.as_u16(),
            body_text.chars().take(160).collect::<String>()
        ));
    }

    let json: serde_json::Value = serde_json::from_str(&body_text)
        .map_err(|e| format!("Phản hồi JSON từ Cloudflare không hợp lệ: {e}"))?;

    let account_id = json
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let token = json
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let warp_enabled = json.get("warp_enabled").and_then(|v| v.as_bool());
    let account_type = json
        .pointer("/account/account_type")
        .and_then(|v| v.as_str())
        .unwrap_or("free")
        .to_owned();

    let v4_raw = json
        .pointer("/config/interface/addresses/v4")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("172.16.0.2");
    let address = if v4_raw.contains('/') {
        v4_raw.to_owned()
    } else {
        format!("{v4_raw}/32")
    };
    validate_address_list(&address).map_err(|e| format!("Địa chỉ WARP không hợp lệ: {e}"))?;

    let peer = json
        .pointer("/config/peers/0")
        .ok_or_else(|| "Cloudflare API không trả về cấu hình Peer WireGuard.".to_owned())?;
    let peer_pubkey_raw = peer
        .get("public_key")
        .and_then(|v| v.as_str())
        .unwrap_or(WARP_DEFAULT_PEER_PUBKEY);
    let peer_public_key = validate_wg_key("WARP Peer PublicKey", peer_pubkey_raw)
        .map_err(|e| format!("Khóa peer WARP không hợp lệ: {e}"))?;

    let endpoint_v4_raw = peer
        .pointer("/endpoint/v4")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim();
    let endpoint_ip = endpoint_v4_raw
        .rsplit_once(':')
        .map(|(ip, _)| ip)
        .unwrap_or(endpoint_v4_raw)
        .parse::<Ipv4Addr>()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| WARP_DEFAULT_ENDPOINT_IP.to_owned());

    let endpoint_port = peer
        .pointer("/endpoint/ports/0")
        .and_then(|v| v.as_u64())
        .and_then(|p| u16::try_from(p).ok())
        .filter(|&p| p > 0)
        .unwrap_or(WARP_DEFAULT_PORT);

    if warp_enabled != Some(true) && !account_id.is_empty() && !token.is_empty() {
        let patch_url = format!("{WARP_API_REG_URL}/{account_id}");
        if let Err(err) = client
            .patch(&patch_url)
            .bearer_auth(&token)
            .header("Content-Type", "application/json; charset=UTF-8")
            .header("User-Agent", "okhttp/3.12.1")
            .header("CF-Client-Version", "a-6.10-2158")
            .json(&serde_json::json!({ "warp_enabled": true }))
            .send()
            .await
        {
            warn!(error = %err, "Failed patching warp_enabled=true after registration");
        }
    }

    Ok(WarpProfile {
        private_key: private_key_b64,
        peer_public_key,
        address,
        dns: WARP_DEFAULT_DNS.to_owned(),
        endpoint_ip,
        endpoint_port,
        mtu: WARP_DEFAULT_MTU,
        account_id,
        account_type,
        colo: None,
        country: None,
        city: None,
        latitude: None,
        longitude: None,
        ping_ms: None,
    })
}

fn split_endpoint_host_port(raw: &str) -> Result<(&str, u16), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Endpoint trống.".to_owned());
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else {
            return Err("Endpoint IPv6 thiếu dấu ']'. ".to_owned());
        };
        let port = after
            .strip_prefix(':')
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|&p| p > 0)
            .unwrap_or(WARP_DEFAULT_PORT);
        return Ok((host, port));
    }
    if let Some((host, port_str)) = trimmed.rsplit_once(':') {
        let port = port_str
            .trim()
            .parse::<u16>()
            .map_err(|_| format!("Port Endpoint không hợp lệ: '{port_str}'"))?;
        if port == 0 {
            return Err("Port Endpoint phải từ 1..65535.".to_owned());
        }
        return Ok((host.trim(), port));
    }
    Ok((trimmed, WARP_DEFAULT_PORT))
}

/// Parses a `wgcf-profile.conf` (or compatible Cloudflare WARP WireGuard `.conf`) file into a `WarpProfile`.
pub fn parse_warp_conf(content: &str) -> Result<WarpProfile, String> {
    if content.contains('\0') {
        return Err("File cấu hình WARP chứa ký tự null không hợp lệ.".to_owned());
    }
    let stripped = content.strip_prefix('\u{FEFF}').unwrap_or(content);

    #[derive(Copy, Clone, Eq, PartialEq)]
    enum Section {
        None,
        Interface,
        Peer,
    }

    let mut section = Section::None;
    let mut seen_interface = false;
    let mut private_key: Option<String> = None;
    let mut address: Option<String> = None;
    let mut dns: Option<String> = None;
    let mut mtu: Option<u16> = None;
    let mut peer_pubkey: Option<String> = None;
    let mut endpoint_raw: Option<String> = None;

    for raw_line in stripped.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let sec = line[1..line.len() - 1].trim();
            if sec.eq_ignore_ascii_case("Interface") {
                section = Section::Interface;
                seen_interface = true;
            } else if sec.eq_ignore_ascii_case("Peer") {
                section = Section::Peer;
            } else {
                section = Section::None;
            }
            continue;
        }
        let Some((k_raw, v_raw)) = line.split_once('=') else {
            continue;
        };
        let key = k_raw.trim();
        let val = v_raw.trim();
        if val.chars().any(char::is_control) {
            return Err(format!("Trường '{key}' chứa ký tự điều khiển không hợp lệ."));
        }

        match section {
            Section::Interface => {
                if key.eq_ignore_ascii_case("PrivateKey") {
                    private_key = Some(validate_wg_key("PrivateKey", val).map_err(|e| e.to_string())?);
                } else if key.eq_ignore_ascii_case("Address") {
                    let validated = validate_address_list(val).map_err(|e| e.to_string())?;
                    address = Some(keep_ipv4_cidrs(&validated));
                } else if key.eq_ignore_ascii_case("DNS") {
                    dns = Some(validate_dns_list(val).map_err(|e| e.to_string())?);
                } else if key.eq_ignore_ascii_case("MTU") {
                    let parsed = val
                        .parse::<u16>()
                        .map_err(|_| format!("MTU không hợp lệ: '{val}'"))?;
                    if !(1200..=1500).contains(&parsed) {
                        return Err(format!("MTU phải nằm trong khoảng 1200..1500 (nhận {parsed})."));
                    }
                    mtu = Some(parsed);
                }
            }
            Section::Peer => {
                if key.eq_ignore_ascii_case("PublicKey") {
                    peer_pubkey =
                        Some(validate_wg_key("PublicKey", val).map_err(|e| e.to_string())?);
                } else if key.eq_ignore_ascii_case("Endpoint") {
                    endpoint_raw = Some(val.to_owned());
                }
            }
            Section::None => {}
        }
    }

    if !seen_interface {
        return Err("File .conf thiếu mục [Interface] hợp lệ.".to_owned());
    }
    let Some(private_key) = private_key else {
        return Err("Không tìm thấy PrivateKey hợp lệ trong mục [Interface].".to_owned());
    };

    let (endpoint_ip, endpoint_port) = if let Some(ep) = endpoint_raw {
        let (host, port) = split_endpoint_host_port(&ep)?;
        let ip = match host.parse::<IpAddr>() {
            Ok(IpAddr::V4(v4)) => v4.to_string(),
            Ok(IpAddr::V6(_)) | Err(_) => WARP_DEFAULT_ENDPOINT_IP.to_owned(),
        };
        (ip, port)
    } else {
        (WARP_DEFAULT_ENDPOINT_IP.to_owned(), WARP_DEFAULT_PORT)
    };

    Ok(WarpProfile {
        private_key,
        peer_public_key: peer_pubkey.unwrap_or_else(|| WARP_DEFAULT_PEER_PUBKEY.to_owned()),
        address: address.unwrap_or_else(|| WARP_DEFAULT_ADDRESS.to_owned()),
        dns: dns.unwrap_or_else(|| WARP_DEFAULT_DNS.to_owned()),
        endpoint_ip,
        endpoint_port,
        mtu: mtu.unwrap_or(WARP_DEFAULT_MTU),
        account_id: "imported".to_owned(),
        account_type: "imported".to_owned(),
        colo: None,
        country: None,
        city: None,
        latitude: None,
        longitude: None,
        ping_ms: None,
    })
}

/// Resolves `WARP_DEFAULT_ENDPOINT_HOST` (`engage.cloudflareclient.com`) to an IPv4 endpoint
/// if `profile.endpoint_ip` is missing or invalid.
pub async fn resolve_warp_endpoint(profile: &mut WarpProfile) {
    if let Ok(addrs) = lookup_host((WARP_DEFAULT_ENDPOINT_HOST, profile.endpoint_port)).await {
        for addr in addrs {
            if let SocketAddr::V4(v4) = addr {
                profile.endpoint_ip = v4.ip().to_string();
                return;
            }
        }
    }
}

fn apply_trace_to_profile(profile: &mut WarpProfile, trace: &WarpTraceInfo, via_tunnel: bool) {
    if let Some(colo) = &trace.colo {
        profile.colo = Some(colo.clone());
        if let Some((iso, city, lat, lon)) = lookup_cloudflare_colo(colo) {
            profile.country = Some(iso.to_owned());
            profile.city = Some(city.to_owned());
            profile.latitude = Some(lat);
            profile.longitude = Some(lon);
        }
    }
    if profile.country.is_none() {
        if let Some(loc) = &trace.loc {
            profile.country = Some(loc.clone());
        }
    }
    if via_tunnel {
        match trace.warp_mode.as_deref() {
            Some("plus") => profile.account_type = "plus".to_owned(),
            Some("on") => profile.account_type = "free".to_owned(),
            _ => {}
        }
    }
    if let Some(rtt) = trace.rtt_ms {
        if rtt.is_finite() && rtt >= 0.0 {
            profile.ping_ms = Some(rtt);
        }
    }
}

/// Probes `http://www.cloudflare.com/cdn-cgi/trace` inside a temporary `boringtun` WireGuard
/// tunnel to detect the connected Cloudflare PoP (`colo`), verify tunnel keys, and measure RTT.
/// Falls back to direct trace fetch if UDP/tunnel probing is blocked locally.
pub async fn probe_warp_pop_and_ping(profile: &mut WarpProfile) -> Result<WarpTraceInfo, String> {
    if profile.endpoint_ip.trim().is_empty()
        || profile.endpoint_ip == WARP_DEFAULT_ENDPOINT_IP
    {
        resolve_warp_endpoint(profile).await;
    }

    let cf_ip = match lookup_host(("www.cloudflare.com", 80)).await {
        Ok(addrs) => addrs
            .filter_map(|a| match a {
                SocketAddr::V4(v4) => Some(*v4.ip()),
                SocketAddr::V6(_) => None,
            })
            .next(),
        Err(_) => None,
    };

    if let Some(target_ip) = cf_ip {
        let local_ip = parse_first_ipv4(&profile.address);
        match probe_http_get_via_tunnel(
            &profile.endpoint_ip,
            &profile.peer_public_key,
            &profile.private_key,
            local_ip,
            profile.endpoint_port,
            target_ip,
            "www.cloudflare.com",
            "/cdn-cgi/trace",
            Duration::from_secs(4),
        )
        .await
        {
            Ok((body, rtt_ms)) => {
                let mut trace = parse_cloudflare_trace(&body);
                trace.rtt_ms = Some(rtt_ms);
                apply_trace_to_profile(profile, &trace, true);
                return Ok(trace);
            }
            Err(err) => {
                debug!(error = %err, "In-tunnel WARP trace failed; falling back to direct trace");
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|e| format!("Không khởi tạo HTTP client kiểm tra WARP PoP: {e}"))?;
    let started = std::time::Instant::now();
    let resp = client
        .get("http://www.cloudflare.com/cdn-cgi/trace")
        .send()
        .await
        .map_err(|e| format!("Không kiểm tra được PoP Cloudflare: {e}"))?;
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Lỗi đọc phản hồi trace Cloudflare: {e}"))?;
    let mut trace = parse_cloudflare_trace(&body);
    trace.rtt_ms = Some(started.elapsed().as_secs_f64() * 1000.0);
    apply_trace_to_profile(profile, &trace, false);
    Ok(trace)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MemoryStore {
        entries: Mutex<std::collections::HashMap<(String, String), String>>,
    }

    impl MemoryStore {
        fn new() -> Self {
            Self {
                entries: Mutex::new(std::collections::HashMap::new()),
            }
        }
    }

    impl CredentialStore for MemoryStore {
        fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, StorageError> {
            Ok(self
                .entries
                .lock()
                .unwrap()
                .get(&(service.to_owned(), username.to_owned()))
                .cloned())
        }

        fn set_password(
            &self,
            service: &str,
            username: &str,
            password: &str,
        ) -> Result<(), StorageError> {
            self.entries
                .lock()
                .unwrap()
                .insert((service.to_owned(), username.to_owned()), password.to_owned());
            Ok(())
        }

        fn delete_password(&self, service: &str, username: &str) -> Result<(), StorageError> {
            self.entries
                .lock()
                .unwrap()
                .remove(&(service.to_owned(), username.to_owned()));
            Ok(())
        }
    }

    #[test]
    fn test_parse_warp_conf_valid_and_invalid() {
        let valid = format!(
            "[Interface]\n\
             PrivateKey = {}\n\
             Address = 172.16.0.2/32, 2606:4700:110:8400::2/128\n\
             DNS = 1.1.1.1\n\
             MTU = 1280\n\
             [Peer]\n\
             PublicKey = {WARP_DEFAULT_PEER_PUBKEY}\n\
             AllowedIPs = 0.0.0.0/0\n\
             Endpoint = engage.cloudflareclient.com:2408\n",
            STANDARD.encode([9u8; 32])
        );
        let parsed = parse_warp_conf(&valid).expect("valid wgcf profile parses");
        assert_eq!(parsed.address, "172.16.0.2/32");
        assert_eq!(parsed.dns, "1.1.1.1");
        assert_eq!(parsed.mtu, 1280);
        assert_eq!(parsed.endpoint_port, 2408);
        assert_eq!(parsed.peer_public_key, WARP_DEFAULT_PEER_PUBKEY);

        assert!(parse_warp_conf("[Peer]\nEndpoint = 1.2.3.4:2408\n").is_err());
        assert!(parse_warp_conf("[Interface]\nAddress = 172.16.0.2/32\n").is_err());
    }

    #[test]
    fn test_parse_cloudflare_trace_and_colo_lookup() {
        let raw = "fl=582f226\nh=www.cloudflare.com\ncolo=HKG\nloc=VN\nwarp=on\n";
        let trace = parse_cloudflare_trace(raw);
        assert_eq!(trace.colo.as_deref(), Some("HKG"));
        assert_eq!(trace.loc.as_deref(), Some("VN"));
        assert_eq!(trace.warp_mode.as_deref(), Some("on"));

        let raw_plus = "fl=582f226\nh=www.cloudflare.com\ncolo=SIN\nloc=SG\nwarp=plus\n";
        let plus_trace = parse_cloudflare_trace(raw_plus);
        assert_eq!(plus_trace.warp_mode.as_deref(), Some("plus"));

        let (iso, city, lat, lon) = lookup_cloudflare_colo("HKG").expect("HKG coords");
        assert_eq!(iso, "HK");
        assert_eq!(city, "Hong Kong");
        assert!((lat - 22.32).abs() < 0.01 && (lon - 114.17).abs() < 0.01);
        assert_eq!(lookup_cloudflare_colo("SIN").unwrap().0, "SG");
        assert_eq!(lookup_cloudflare_colo("SGN").unwrap().0, "VN");
        assert!(lookup_cloudflare_colo("UNKNOWN").is_none());
    }

    #[test]
    fn test_warp_plus_detection_and_trace_tunnel_guard() {
        let mut profile = WarpProfile {
            private_key: STANDARD.encode([4u8; 32]),
            peer_public_key: WARP_DEFAULT_PEER_PUBKEY.to_owned(),
            address: WARP_DEFAULT_ADDRESS.to_owned(),
            dns: WARP_DEFAULT_DNS.to_owned(),
            endpoint_ip: "162.159.192.5".to_owned(),
            endpoint_port: 2408,
            mtu: 1280,
            account_id: "imported".to_owned(),
            account_type: "imported".to_owned(),
            colo: None,
            country: None,
            city: None,
            latitude: None,
            longitude: None,
            ping_ms: None,
        };
        assert!(!profile.is_warp_plus());
        assert_eq!(profile.display_brand(), "Cloudflare WARP");

        // In-tunnel trace returning warp=plus upgrades imported profile to WARP+.
        let plus_trace = parse_cloudflare_trace("colo=HKG\nloc=HK\nwarp=plus\n");
        apply_trace_to_profile(&mut profile, &plus_trace, true);
        assert_eq!(profile.account_type, "plus");
        assert!(profile.is_warp_plus());
        assert_eq!(profile.display_brand(), "Cloudflare WARP+");
        let plus_node = profile.to_server_node();
        assert_eq!(plus_node.name, "Cloudflare WARP+ (HKG)");
        assert!(is_warp_server(&plus_node));
        assert!(is_warp_plus_server(&plus_node));

        // Direct fallback outside the tunnel returning warp=off must NOT overwrite tier.
        let direct_off = parse_cloudflare_trace("colo=SGN\nloc=VN\nwarp=off\n");
        apply_trace_to_profile(&mut profile, &direct_off, false);
        assert_eq!(profile.account_type, "plus");
        assert!(profile.is_warp_plus());

        // In-tunnel trace returning warp=on switches tier back to free.
        let free_trace = parse_cloudflare_trace("colo=SIN\nloc=SG\nwarp=on\n");
        apply_trace_to_profile(&mut profile, &free_trace, true);
        assert_eq!(profile.account_type, "free");
        assert!(!profile.is_warp_plus());
        let free_node = profile.to_server_node();
        assert_eq!(free_node.name, "Cloudflare WARP (SIN)");
        assert!(is_warp_server(&free_node));
        assert!(!is_warp_plus_server(&free_node));
    }

    #[test]
    fn test_warp_profile_to_server_node_and_storage_roundtrip() {
        let store = MemoryStore::new();
        assert_eq!(load_warp_profile(&store).unwrap(), None);

        let mut profile = WarpProfile {
            private_key: STANDARD.encode([3u8; 32]),
            peer_public_key: WARP_DEFAULT_PEER_PUBKEY.to_owned(),
            address: WARP_DEFAULT_ADDRESS.to_owned(),
            dns: WARP_DEFAULT_DNS.to_owned(),
            endpoint_ip: "162.159.192.5".to_owned(),
            endpoint_port: 2408,
            mtu: 1280,
            account_id: "acc-1".to_owned(),
            account_type: "free".to_owned(),
            colo: Some("HKG".to_owned()),
            country: Some("HK".to_owned()),
            city: Some("Hong Kong".to_owned()),
            latitude: Some(22.32),
            longitude: Some(114.17),
            ping_ms: Some(32.0),
        };

        save_warp_profile(&store, &profile).unwrap();
        let loaded = load_warp_profile(&store).unwrap().expect("loaded warp");
        assert_eq!(loaded, profile);

        let node = loaded.to_server_node();
        assert!(is_warp_server(&node));
        assert_eq!(node.name, "Cloudflare WARP (HKG)");
        assert_eq!(node.country, "HK");
        assert_eq!(node.ping_ms, Some(32.0));
        assert_eq!(node.latitude, Some(22.32));

        profile.colo = None;
        assert_eq!(profile.to_server_node().name, "Cloudflare WARP");

        delete_warp_profile(&store).unwrap();
        assert_eq!(load_warp_profile(&store).unwrap(), None);
    }
}
