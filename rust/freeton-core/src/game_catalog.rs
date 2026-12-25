use std::collections::HashSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::header::{ETAG, IF_NONE_MATCH, USER_AGENT};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::game_mode::{GameProbeProtocol, GameRegionGroup};
use crate::APP_VERSION;

/// Default remote URL hosting the shared platform-tagged game catalog.
pub const DEFAULT_GAME_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/datpusheen/FreetonVPN/refs/heads/master/games-catalog.json";

/// Optional environment variable overriding the remote game catalog URL for testing.
pub const GAME_CATALOG_URL_ENV: &str = "FREETON_GAME_CATALOG_URL";

/// Local cache file name persisted beside `servers_cache.json`.
pub const GAME_CATALOG_CACHE_FILE: &str = "games_catalog_cache.json";

/// Supported catalog schema version.
pub const SUPPORTED_GAME_CATALOG_SCHEMA_VERSION: u32 = 1;

/// Auto-refresh TTL (6 hours) before triggering a background remote fetch.
pub const GAME_CATALOG_TTL_SECS: i64 = 6 * 3600;

/// Compile-time embedded default catalog used for instant offline startup and fail-closed fallback.
pub const BUNDLED_GAME_CATALOG_JSON: &str = include_str!("../../../games-catalog.json");

const MAX_SLUG_LEN: usize = 64;
const MAX_DISPLAY_NAME_LEN: usize = 80;
const MAX_ICON_URL_LEN: usize = 512;
const MAX_HOST_LEN: usize = 253;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GamePlatformTag {
    Pc,
    Mobile,
}

impl GamePlatformTag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Mobile => "mobile",
        }
    }

    pub fn parse_known(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pc" => Some(Self::Pc),
            "mobile" => Some(Self::Mobile),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameCatalogSource {
    Remote,
    Cache,
    Bundled,
}

impl GameCatalogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::Cache => "cache",
            Self::Bundled => "bundled",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameCatalogMeta {
    pub source: GameCatalogSource,
    pub revision: u64,
    pub updated_at: String,
    pub last_checked_unix: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameServerTargetEntry {
    pub id: String,
    pub display_name: String,
    pub region: GameRegionGroup,
    pub probe_host: String,
    pub probe_port: u16,
    pub protocol: GameProbeProtocol,
    pub latitude: f64,
    pub longitude: f64,
}

impl GameServerTargetEntry {
    pub fn region_str(&self) -> &'static str {
        match self.region {
            GameRegionGroup::Asia => "asia",
            GameRegionGroup::Europe => "europe",
            GameRegionGroup::Americas => "americas",
        }
    }

    pub fn protocol_str(&self) -> &'static str {
        match self.protocol {
            GameProbeProtocol::HttpKeepAlive => "http_keep_alive",
            GameProbeProtocol::MinecraftSlp => "minecraft_slp",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameProfileEntry {
    pub id: String,
    pub display_name: String,
    pub platforms: Vec<GamePlatformTag>,
    pub icon_url: Option<String>,
    pub servers: Vec<GameServerTargetEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameCatalogDocument {
    pub schema_version: u32,
    pub revision: u64,
    pub updated_at: String,
    pub games: Vec<GameProfileEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoadedGameCatalog {
    pub games: Vec<GameProfileEntry>,
    pub meta: GameCatalogMeta,
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedCatalogDiskPayload {
    raw_json: String,
    last_checked_unix: i64,
    #[serde(default)]
    etag: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawCatalogDoc {
    schema_version: u32,
    revision: u64,
    updated_at: String,
    games: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RawGameEntry {
    id: String,
    display_name: String,
    platforms: Vec<String>,
    #[serde(default)]
    icon_url: Option<String>,
    servers: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct RawServerEntry {
    id: String,
    display_name: String,
    region: String,
    probe_host: String,
    probe_port: u64,
    protocol: String,
    latitude: f64,
    longitude: f64,
}

fn current_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Validates slug matching `^[a-z0-9]+(?:-[a-z0-9]+)*$` with length `1..=64`.
pub fn is_valid_slug_id(s: &str) -> bool {
    if s.is_empty() || s.len() > MAX_SLUG_LEN {
        return false;
    }
    let mut prev_hyphen = true; // disallow leading hyphen
    for b in s.bytes() {
        let is_alnum = b.is_ascii_lowercase() || b.is_ascii_digit();
        if is_alnum {
            prev_hyphen = false;
        } else if b == b'-' && !prev_hyphen {
            prev_hyphen = true;
        } else {
            return false;
        }
    }
    !prev_hyphen // disallow trailing hyphen
}

fn is_valid_display_name(raw: &str) -> Option<String> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_DISPLAY_NAME_LEN {
        return None;
    }
    Some(trimmed.to_owned())
}

fn is_valid_updated_at(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.len() < 10 || trimmed.len() > 40 || trimmed.chars().any(char::is_control) {
        return false;
    }
    let bytes = trimmed.as_bytes();
    bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
}

/// Validates optional `icon_url` (`https://`, max 512 chars, no whitespace/control chars).
pub fn sanitize_icon_url(raw: Option<&str>) -> Option<String> {
    let val = raw?.trim();
    if val.is_empty()
        || val.len() > MAX_ICON_URL_LEN
        || val.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let parsed = Url::parse(val).ok()?;
    if !parsed.scheme().eq_ignore_ascii_case("https") {
        return None;
    }
    parsed.host_str().filter(|h| !h.trim().is_empty())?;
    Some(val.to_owned())
}

/// Validates `probe_host` as a strict IPv4/hostname (no scheme, slash, whitespace, or control chars).
pub fn is_valid_probe_host(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > MAX_HOST_LEN || raw.chars().any(char::is_control) {
        return false;
    }
    if raw.parse::<IpAddr>().is_ok() {
        return true;
    }
    if raw.starts_with('.') || raw.ends_with('.') || raw.contains("..") {
        return false;
    }
    raw.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

fn parse_region(raw: &str) -> Option<GameRegionGroup> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "asia" => Some(GameRegionGroup::Asia),
        "europe" => Some(GameRegionGroup::Europe),
        "americas" => Some(GameRegionGroup::Americas),
        _ => None,
    }
}

fn parse_protocol_known(raw: &str) -> Option<GameProbeProtocol> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "http_keep_alive" => Some(GameProbeProtocol::HttpKeepAlive),
        "minecraft_slp" => Some(GameProbeProtocol::MinecraftSlp),
        _ => None,
    }
}

/// Parses and validates a `games-catalog.json` document strictly (fail-closed at entry/server level).
/// Unknown platform tags and unknown probe protocols are skipped safely for forward compatibility.
pub fn parse_and_validate_catalog(raw_json: &str) -> Result<GameCatalogDocument, String> {
    let raw: RawCatalogDoc = serde_json::from_str(raw_json)
        .map_err(|e| format!("Danh mục game JSON không hợp lệ: {e}"))?;

    if raw.schema_version != SUPPORTED_GAME_CATALOG_SCHEMA_VERSION {
        return Err(format!(
            "Phiên bản schema danh mục game không được hỗ trợ: {}",
            raw.schema_version
        ));
    }
    if raw.revision < 1 {
        return Err("Số revision của danh mục game phải >= 1.".to_owned());
    }
    if !is_valid_updated_at(&raw.updated_at) {
        return Err("Trường updated_at của danh mục game không hợp lệ.".to_owned());
    }

    let mut seen_game_ids = HashSet::new();
    let mut games = Vec::new();

    for raw_game_val in raw.games {
        let Ok(raw_game) = serde_json::from_value::<RawGameEntry>(raw_game_val) else {
            continue;
        };
        if !is_valid_slug_id(&raw_game.id) {
            continue;
        }
        if !seen_game_ids.insert(raw_game.id.clone()) {
            continue;
        }
        let Some(display_name) = is_valid_display_name(&raw_game.display_name) else {
            continue;
        };

        let mut platforms = Vec::new();
        let mut seen_platforms = HashSet::new();
        for p_raw in &raw_game.platforms {
            if let Some(tag) = GamePlatformTag::parse_known(p_raw) {
                if seen_platforms.insert(tag) {
                    platforms.push(tag);
                }
            }
        }
        if platforms.is_empty() {
            continue;
        }

        let icon_url = sanitize_icon_url(raw_game.icon_url.as_deref());

        let mut seen_server_ids = HashSet::new();
        let mut servers = Vec::new();
        for raw_srv_val in raw_game.servers {
            let Ok(raw_srv) = serde_json::from_value::<RawServerEntry>(raw_srv_val) else {
                continue;
            };
            if !is_valid_slug_id(&raw_srv.id) {
                continue;
            }
            if !seen_server_ids.insert(raw_srv.id.clone()) {
                continue;
            }
            let Some(srv_name) = is_valid_display_name(&raw_srv.display_name) else {
                continue;
            };
            let Some(region) = parse_region(&raw_srv.region) else {
                continue;
            };
            if !is_valid_probe_host(&raw_srv.probe_host) {
                continue;
            }
            if raw_srv.probe_port < 1 || raw_srv.probe_port > u64::from(u16::MAX) {
                continue;
            }
            let Some(protocol) = parse_protocol_known(&raw_srv.protocol) else {
                // Unknown future probe protocol: skip this server safely.
                continue;
            };
            if !raw_srv.latitude.is_finite()
                || raw_srv.latitude < -90.0
                || raw_srv.latitude > 90.0
                || !raw_srv.longitude.is_finite()
                || raw_srv.longitude < -180.0
                || raw_srv.longitude > 180.0
            {
                continue;
            }

            servers.push(GameServerTargetEntry {
                id: raw_srv.id,
                display_name: srv_name,
                region,
                probe_host: raw_srv.probe_host,
                probe_port: raw_srv.probe_port as u16,
                protocol,
                latitude: raw_srv.latitude,
                longitude: raw_srv.longitude,
            });
        }

        if servers.is_empty() {
            continue;
        }

        games.push(GameProfileEntry {
            id: raw_game.id,
            display_name,
            platforms,
            icon_url,
            servers,
        });
    }

    if games.is_empty() {
        return Err("Danh mục game không chứa mục hợp lệ nào.".to_owned());
    }

    Ok(GameCatalogDocument {
        schema_version: raw.schema_version,
        revision: raw.revision,
        updated_at: raw.updated_at.trim().to_owned(),
        games,
    })
}

/// Filters a validated catalog document down to games matching `platform`.
pub fn filter_catalog_for_platform(
    doc: &GameCatalogDocument,
    platform: GamePlatformTag,
) -> Vec<GameProfileEntry> {
    doc.games
        .iter()
        .filter(|g| g.platforms.contains(&platform))
        .cloned()
        .collect()
}

/// Loads the compile-time bundled default catalog containing all validated multi-platform games,
/// after verifying at least one entry matches `platform`.
pub fn load_bundled_catalog(platform: GamePlatformTag) -> LoadedGameCatalog {
    let doc = parse_and_validate_catalog(BUNDLED_GAME_CATALOG_JSON)
        .expect("bundled games-catalog.json must always be valid");
    assert!(
        !filter_catalog_for_platform(&doc, platform).is_empty(),
        "bundled games-catalog.json must contain games for {}",
        platform.as_str()
    );
    LoadedGameCatalog {
        games: doc.games,
        meta: GameCatalogMeta {
            source: GameCatalogSource::Bundled,
            revision: doc.revision,
            updated_at: doc.updated_at,
            last_checked_unix: 0,
            etag: None,
        },
    }
}

/// Resolves `games_catalog_cache.json` beside the provided server cache path.
pub fn cache_path_beside(server_cache_path: &Path) -> PathBuf {
    server_cache_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(GAME_CATALOG_CACHE_FILE)
}

/// Loads cached catalog if present, valid, and non-empty for `platform`; otherwise falls back to bundled.
/// Returns all validated multi-platform entries so the UI can filter `pc`/`mobile` live without refetching.
pub fn load_initial_catalog(cache_path: &Path, platform: GamePlatformTag) -> LoadedGameCatalog {
    if let Ok(content) = fs::read_to_string(cache_path) {
        if let Ok(disk) = serde_json::from_str::<CachedCatalogDiskPayload>(&content) {
            if let Ok(doc) = parse_and_validate_catalog(&disk.raw_json) {
                if !filter_catalog_for_platform(&doc, platform).is_empty() {
                    return LoadedGameCatalog {
                        games: doc.games,
                        meta: GameCatalogMeta {
                            source: GameCatalogSource::Cache,
                            revision: doc.revision,
                            updated_at: doc.updated_at,
                            last_checked_unix: disk.last_checked_unix,
                            etag: disk.etag,
                        },
                    };
                }
            }
        }
    }
    load_bundled_catalog(platform)
}

pub fn save_cached_catalog(
    cache_path: &Path,
    raw_json: &str,
    etag: Option<String>,
    last_checked_unix: i64,
) -> Result<(), String> {
    if let Some(parent) = cache_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let payload = CachedCatalogDiskPayload {
        raw_json: raw_json.to_owned(),
        last_checked_unix,
        etag,
    };
    let encoded = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    fs::write(cache_path, encoded).map_err(|e| e.to_string())
}

pub fn is_catalog_stale(meta: &GameCatalogMeta, now_unix: i64) -> bool {
    meta.last_checked_unix <= 0 || (now_unix - meta.last_checked_unix) >= GAME_CATALOG_TTL_SECS
}

pub fn resolve_catalog_url(override_url: Option<&str>) -> String {
    if let Some(u) = override_url.map(str::trim).filter(|s| !s.is_empty()) {
        return u.to_owned();
    }
    if let Ok(env_url) = std::env::var(GAME_CATALOG_URL_ENV) {
        let trimmed = env_url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    DEFAULT_GAME_CATALOG_URL.to_owned()
}

pub fn validate_catalog_url(raw_url: &str) -> Result<Url, String> {
    let parsed = Url::parse(raw_url.trim()).map_err(|e| format!("URL danh mục game không hợp lệ: {e}"))?;
    let scheme = parsed.scheme();
    if scheme.eq_ignore_ascii_case("https") {
        return Ok(parsed);
    }
    // Allow loopback HTTP strictly for automated tests / local preview servers.
    if scheme.eq_ignore_ascii_case("http") {
        if let Some(host) = parsed.host_str() {
            if host.eq_ignore_ascii_case("localhost")
                || host == "127.0.0.1"
                || host == "::1"
                || host == "[::1]"
            {
                return Ok(parsed);
            }
        }
    }
    Err("URL danh mục game phải sử dụng HTTPS.".to_owned())
}

pub enum RemoteCatalogOutcome {
    NotModified { checked_unix: i64 },
    Updated(LoadedGameCatalog),
}

/// Fetches the remote `games-catalog.json`, validates fail-closed for `platform`, persists cache on
/// success, and preserves existing cache on 304/error/empty-platform result.
pub async fn fetch_and_cache_remote_catalog(
    url_override: Option<&str>,
    cache_path: &Path,
    platform: GamePlatformTag,
    prior_etag: Option<&str>,
) -> Result<RemoteCatalogOutcome, String> {
    let url_str = resolve_catalog_url(url_override);
    let url = validate_catalog_url(&url_str)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("Không tạo được HTTP client: {e}"))?;

    let mut req = client
        .get(url)
        .header(USER_AGENT, format!("FreetonVPN/{APP_VERSION}"));
    if let Some(etag) = prior_etag.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.header(IF_NONE_MATCH, etag);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("Không tải được danh mục game từ xa: {e}"))?;

    let now_unix = current_unix_secs();
    if resp.status() == StatusCode::NOT_MODIFIED {
        return Ok(RemoteCatalogOutcome::NotModified {
            checked_unix: now_unix,
        });
    }
    if !resp.status().is_success() {
        return Err(format!(
            "Máy chủ danh mục game trả về mã lỗi HTTP {}.",
            resp.status().as_u16()
        ));
    }

    let etag = resp
        .headers()
        .get(ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let raw_json = resp
        .text()
        .await
        .map_err(|e| format!("Không đọc được nội dung danh mục game: {e}"))?;

    let doc = parse_and_validate_catalog(&raw_json)?;
    if filter_catalog_for_platform(&doc, platform).is_empty() {
        return Err(format!(
            "Danh mục game từ xa không có trò chơi hợp lệ nào cho nền tảng '{}'.",
            platform.as_str()
        ));
    }

    let _ = save_cached_catalog(cache_path, &raw_json, etag.clone(), now_unix);
    Ok(RemoteCatalogOutcome::Updated(LoadedGameCatalog {
        games: doc.games,
        meta: GameCatalogMeta {
            source: GameCatalogSource::Remote,
            revision: doc.revision,
            updated_at: doc.updated_at,
            last_checked_unix: now_unix,
            etag,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_is_valid_for_both_pc_and_mobile() {
        let pc = load_bundled_catalog(GamePlatformTag::Pc);
        let mobile = load_bundled_catalog(GamePlatformTag::Mobile);

        assert_eq!(pc.meta.source, GameCatalogSource::Bundled);
        assert_eq!(pc.games.len(), 3);
        assert!(pc.games.iter().any(|g| g.id == "valorant"));
        assert!(pc.games.iter().any(|g| g.id == "minecraft"));
        assert!(pc.games.iter().any(|g| g.id == "roblox"));

        // Both platforms now receive the full validated catalog so UI can filter PC/Mobile live.
        assert_eq!(mobile.games.len(), 3);
        assert!(mobile.games.iter().any(|g| g.id == "valorant"));
        assert!(mobile.games.iter().any(|g| g.id == "minecraft"));
        assert!(mobile.games.iter().any(|g| g.id == "roblox"));

        let parsed = parse_and_validate_catalog(BUNDLED_GAME_CATALOG_JSON).unwrap();
        let mobile_filtered = filter_catalog_for_platform(&parsed, GamePlatformTag::Mobile);
        assert_eq!(mobile_filtered.len(), 2);
        assert!(!mobile_filtered.iter().any(|g| g.id == "valorant"));
    }

    #[test]
    fn validation_rejects_bad_schema_and_skips_bad_entries_or_unknown_protocols() {
        let bad_schema = r#"{"schema_version":99,"revision":1,"updated_at":"2026-12-25","games":[]}"#;
        assert!(parse_and_validate_catalog(bad_schema).is_err());

        let mixed = r#"{
          "schema_version": 1,
          "revision": 3,
          "updated_at": "2026-12-25",
          "games": [
            {
              "id": "-bad-id-",
              "display_name": "Bad Slug",
              "platforms": ["mobile"],
              "servers": [{"id":"s1","display_name":"SG","region":"asia","probe_host":"example.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.0,"longitude":103.0}]
            },
            {
              "id": "good-mobile",
              "display_name": "Good Mobile",
              "platforms": ["mobile", "future_console"],
              "icon_url": "http://insecure.example.com/icon.png",
              "servers": [
                {"id":"bad-port","display_name":"Bad","region":"asia","probe_host":"example.com","probe_port":70000,"protocol":"http_keep_alive","latitude":1.0,"longitude":103.0},
                {"id":"bad-host","display_name":"Bad","region":"asia","probe_host":"https://evil.com/x","probe_port":80,"protocol":"http_keep_alive","latitude":1.0,"longitude":103.0},
                {"id":"bad-lat","display_name":"Bad","region":"asia","probe_host":"example.com","probe_port":80,"protocol":"http_keep_alive","latitude":95.0,"longitude":103.0},
                {"id":"future-proto","display_name":"Future","region":"asia","probe_host":"example.com","probe_port":80,"protocol":"future_udp_v9","latitude":1.0,"longitude":103.0},
                {"id":"sg-valid","display_name":"Singapore","region":"asia","probe_host":"dynamodb.ap-southeast-1.amazonaws.com","probe_port":80,"protocol":"http_keep_alive","latitude":1.35,"longitude":103.82}
              ]
            },
            {
              "id": "only-future-proto",
              "display_name": "Skipped Game",
              "platforms": ["mobile"],
              "servers": [
                {"id":"f1","display_name":"Future","region":"asia","probe_host":"example.com","probe_port":80,"protocol":"future_udp_v9","latitude":1.0,"longitude":103.0}
              ]
            }
          ]
        }"#;
        let doc = parse_and_validate_catalog(mixed).expect("mixed doc should parse valid subset");
        assert_eq!(doc.games.len(), 1);
        let g = &doc.games[0];
        assert_eq!(g.id, "good-mobile");
        assert_eq!(g.platforms, vec![GamePlatformTag::Mobile]);
        assert!(g.icon_url.is_none(), "non-HTTPS icon_url must be rejected");
        assert_eq!(g.servers.len(), 1);
        assert_eq!(g.servers[0].id, "sg-valid");

        assert!(sanitize_icon_url(Some("https://example.com/icon.png")).is_some());
        let too_long = format!("https://example.com/{}.png", "a".repeat(520));
        assert!(sanitize_icon_url(Some(&too_long)).is_none());
        assert!(!is_valid_slug_id("double--dash"));
        assert!(!is_valid_slug_id("UpperCase"));
        assert!(!is_valid_probe_host("bad host"));
        assert!(!is_valid_probe_host("bad\nhost"));
    }

    #[test]
    fn cache_persistence_and_corrupt_fallback() {
        let dir = std::env::temp_dir().join(format!("freeton-game-cat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cache_file = dir.join(GAME_CATALOG_CACHE_FILE);

        // Missing cache -> bundled
        let initial = load_initial_catalog(&cache_file, GamePlatformTag::Mobile);
        assert_eq!(initial.meta.source, GameCatalogSource::Bundled);

        // Save valid remote JSON
        let custom = r#"{
          "schema_version": 1,
          "revision": 7,
          "updated_at": "2026-12-26",
          "games": [{
            "id": "cod-mobile",
            "display_name": "Call of Duty Mobile",
            "platforms": ["mobile"],
            "icon_url": "https://cdn.example.com/codm.png",
            "servers": [{
              "id": "codm-sg",
              "display_name": "Singapore",
              "region": "asia",
              "probe_host": "dynamodb.ap-southeast-1.amazonaws.com",
              "probe_port": 80,
              "protocol": "http_keep_alive",
              "latitude": 1.35,
              "longitude": 103.82
            }]
          }]
        }"#;
        save_cached_catalog(&cache_file, custom, Some("\"etag-7\"".to_owned()), 1_000).unwrap();

        let from_cache = load_initial_catalog(&cache_file, GamePlatformTag::Mobile);
        assert_eq!(from_cache.meta.source, GameCatalogSource::Cache);
        assert_eq!(from_cache.meta.revision, 7);
        assert_eq!(from_cache.meta.etag.as_deref(), Some("\"etag-7\""));
        assert_eq!(from_cache.games[0].id, "cod-mobile");

        // PC sees zero games in that mobile-only cache -> safely falls back to bundled!
        let pc_fallback = load_initial_catalog(&cache_file, GamePlatformTag::Pc);
        assert_eq!(pc_fallback.meta.source, GameCatalogSource::Bundled);

        // Corrupt cache -> safely falls back to bundled
        fs::write(&cache_file, "{corrupt").unwrap();
        let corrupt = load_initial_catalog(&cache_file, GamePlatformTag::Mobile);
        assert_eq!(corrupt.meta.source, GameCatalogSource::Bundled);

        assert!(is_catalog_stale(&from_cache.meta, 1_000 + GAME_CATALOG_TTL_SECS));
        assert!(!is_catalog_stale(&from_cache.meta, 1_000 + 60));

        let _ = fs::remove_dir_all(&dir);
    }
}
