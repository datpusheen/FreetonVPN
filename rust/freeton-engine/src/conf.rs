use freeton_core::storage::ClientConfig;
use freeton_core::wg::{validate_address_list, validate_dns_list, validate_wg_key};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedWireGuardConf {
    pub private_key: String,
    pub address: Option<String>,
    pub dns: Option<String>,
}

/// Parses `[Interface]` `PrivateKey`, `Address`, and `DNS` fields from a WireGuard `.conf` file.
pub fn parse_wireguard_conf(content: &str) -> Result<ParsedWireGuardConf, String> {
    if content.contains('\0') {
        return Err("File cấu hình chứa ký tự null không hợp lệ.".to_owned());
    }

    let stripped = content.strip_prefix('\u{FEFF}').unwrap_or(content);
    let mut seen_interface = false;
    let mut in_interface = false;
    let mut private_key: Option<String> = None;
    let mut address: Option<String> = None;
    let mut dns: Option<String> = None;

    for raw_line in stripped.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = line[1..line.len() - 1].trim();
            in_interface = section.eq_ignore_ascii_case("Interface");
            if in_interface {
                seen_interface = true;
            }
            continue;
        }
        if !in_interface {
            continue;
        }
        let Some((key_raw, val_raw)) = line.split_once('=') else {
            continue;
        };
        let key = key_raw.trim();
        let val = val_raw.trim();
        if val.chars().any(char::is_control) {
            return Err(format!(
                "Trường '{key}' trong file .conf chứa ký tự điều khiển không hợp lệ."
            ));
        }

        if key.eq_ignore_ascii_case("PrivateKey") {
            let validated = validate_wg_key("PrivateKey", val).map_err(|e| e.to_string())?;
            private_key = Some(validated);
        } else if key.eq_ignore_ascii_case("Address") {
            let validated = validate_address_list(val).map_err(|e| e.to_string())?;
            address = Some(validated);
        } else if key.eq_ignore_ascii_case("DNS") {
            let validated = validate_dns_list(val).map_err(|e| e.to_string())?;
            dns = Some(validated);
        }
    }

    if !seen_interface {
        return Err("File .conf thiếu mục [Interface] hợp lệ.".to_owned());
    }

    let Some(private_key) = private_key else {
        return Err("Không tìm thấy trường PrivateKey hợp lệ trong mục [Interface].".to_owned());
    };

    Ok(ParsedWireGuardConf {
        private_key,
        address,
        dns,
    })
}

#[allow(dead_code)]
pub fn apply_imported_conf(config: &mut ClientConfig, parsed: &ParsedWireGuardConf) {
    config.private_key = parsed.private_key.clone();
    config.public_key.clear();
    if let Some(addr) = &parsed.address {
        config.address = addr.clone();
    }
    if let Some(dns) = &parsed.dns {
        config.dns = dns.clone();
    }
    config.expiration = 0;
}

/// Validates that an external browser URL uses strict `https://` with a non-empty host.
pub fn validate_https_browser_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err("URL trình duyệt không hợp lệ.".to_owned());
    }
    let parsed = Url::parse(trimmed).map_err(|err| format!("URL không hợp lệ: {err}"))?;
    if !parsed.scheme().eq_ignore_ascii_case("https") {
        return Err(format!(
            "Chỉ cho phép mở URL HTTPS an toàn trong trình duyệt (từ chối giao thức '{}').",
            parsed.scheme()
        ));
    }
    if parsed.host_str().is_none_or(|h| h.trim().is_empty()) {
        return Err("URL HTTPS thiếu tên miền hợp lệ.".to_owned());
    }
    Ok(trimmed.to_owned())
}
