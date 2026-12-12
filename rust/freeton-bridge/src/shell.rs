use std::io;
use std::path::{Path, PathBuf};

use freeton_core::logging::{
    app_log_dir, build_realtime_log_viewer_script, clean_display_path,
    encode_powershell_encoded_command, service_log_dir, APP_LOG_FILE_NAME, SERVICE_LOG_FILE_NAME,
    TUNNEL_LOG_FILE_NAME,
};
use freeton_core::storage::ClientConfig;
use freeton_core::wg::{validate_address_list, validate_dns_list, validate_wg_key};
use url::Url;
use windows::core::{w, PCWSTR};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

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
    Ok(parsed.to_string())
}

fn resolve_flutter_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    for name in ["FreetonVPN.exe", "freeton_flutter.exe"] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_flutter_exe_path() -> PathBuf {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(parent) = cur.parent() {
            if let Some(candidate) = resolve_flutter_exe_in_dir(parent) {
                return candidate;
            }
        }
        return cur;
    }
    PathBuf::from("FreetonVPN.exe")
}

pub fn resolve_service_exe_path() -> Option<PathBuf> {
    if let Ok(cur) = std::env::current_exe() {
        if let Some(parent) = cur.parent() {
            let sibling = parent.join("FreetonVPNService.exe");
            if sibling.is_file() {
                return Some(sibling);
            }
            for ancestor in cur.ancestors().skip(1).take(6) {
                let target_rel = ancestor
                    .join("rust")
                    .join("target")
                    .join("release")
                    .join("FreetonVPNService.exe");
                if target_rel.is_file() {
                    return Some(target_rel);
                }
            }
        }
    }
    let prog_files = PathBuf::from(r"C:\Program Files\FreetonVPN\FreetonVPNService.exe");
    if prog_files.is_file() {
        return Some(prog_files);
    }
    None
}

struct ComStaGuard {
    should_uninit: bool,
}

impl ComStaGuard {
    fn enter() -> Self {
        let hr = unsafe {
            CoInitializeEx(
                None,
                COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE,
            )
        };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComStaGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn open_https_url(raw: &str) -> Result<(), String> {
    let safe_url = validate_https_browser_url(raw)?;
    let _com = ComStaGuard::enter();
    let url_w: Vec<u16> = safe_url.encode_utf16().chain(Some(0)).collect();
    let hinst = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(url_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = hinst.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        let err = io::Error::last_os_error();
        Err(format!("Không thể mở trình duyệt (mã ShellExecuteW={code}: {err})."))
    }
}

pub fn open_log_folder() -> Result<(), String> {
    let dir = app_log_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Không thể tạo thư mục log {}: {e}", dir.display()))?;
    let _com = ComStaGuard::enter();
    let display = clean_display_path(&dir);
    let dir_w: Vec<u16> = display.encode_utf16().chain(Some(0)).collect();
    let hinst = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(dir_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = hinst.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        let err = io::Error::last_os_error();
        Err(format!("Không thể mở thư mục log (mã ShellExecuteW={code}: {err})."))
    }
}

pub fn open_realtime_log_cli() -> Result<(), String> {
    let app_log = app_log_dir().join(APP_LOG_FILE_NAME);
    let svc_dir = service_log_dir();
    let svc_log = svc_dir.join(SERVICE_LOG_FILE_NAME);
    let tun_log = svc_dir.join(TUNNEL_LOG_FILE_NAME);
    let script = build_realtime_log_viewer_script(&app_log, &svc_log, &tun_log);
    let encoded = encode_powershell_encoded_command(&script);

    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    std::process::Command::new("powershell.exe")
        .args(["-NoLogo", "-NoProfile", "-NoExit", "-EncodedCommand", &encoded])
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Không thể mở PowerShell CLI xem log realtime: {e}"))
}

pub fn launch_elevated(target: &Path, args: &str) -> Result<(), String> {
    let _com = ComStaGuard::enter();
    let display = clean_display_path(target);
    let target_w: Vec<u16> = display.encode_utf16().chain(Some(0)).collect();
    let trimmed_args = args.trim();
    let args_w: Option<Vec<u16>> = if trimmed_args.is_empty() {
        None
    } else {
        Some(trimmed_args.encode_utf16().chain(Some(0)).collect())
    };
    let args_ptr = args_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
    let dir_w: Option<Vec<u16>> = target.parent().map(|p| {
        clean_display_path(p)
            .encode_utf16()
            .chain(Some(0))
            .collect()
    });
    let dir_ptr = dir_w
        .as_ref()
        .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));

    let hinst = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(target_w.as_ptr()),
            args_ptr,
            dir_ptr,
            SW_SHOWNORMAL,
        )
    };
    let code = hinst.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        let last_err = io::Error::last_os_error();
        if last_err.raw_os_error() == Some(1223) || code == 5 {
            Err("Người dùng đã từ chối cấp quyền quản trị (UAC) hoặc không có quyền thực thi.".to_owned())
        } else {
            Err(format!(
                "Không thể khởi chạy tiến trình với quyền quản trị (mã ShellExecuteW={code}: {last_err})."
            ))
        }
    }
}

pub fn pick_open_conf_file(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("WireGuard Config", &["conf"])
        .set_title(title)
        .pick_file()
}

pub fn pick_save_conf_file(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("WireGuard Config", &["conf"])
        .set_title("Xuất cấu hình WireGuard (.conf)")
        .set_file_name(default_name)
        .save_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_wireguard_conf_extracts_fields_and_rejects_bad_input() {
        let valid_key = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAE=";
        let raw = format!(
            "[Interface]\nPrivateKey = {valid_key}\nAddress = 10.2.0.5/32\nDNS = 1.1.1.1\n"
        );
        let parsed = parse_wireguard_conf(&raw).unwrap();
        assert_eq!(parsed.private_key, valid_key);
        assert_eq!(parsed.address.as_deref(), Some("10.2.0.5/32"));
        assert_eq!(parsed.dns.as_deref(), Some("1.1.1.1"));

        assert!(parse_wireguard_conf("[Peer]\nPublicKey = abc").is_err());
        assert!(parse_wireguard_conf("abc\0def").is_err());
    }

    #[test]
    fn validate_https_browser_url_blocks_non_https() {
        assert!(validate_https_browser_url("https://github.com/datpusheen/FreetonVPN").is_ok());
        assert!(validate_https_browser_url("http://example.com").is_err());
        assert!(validate_https_browser_url("file:///C:/Windows/calc.exe").is_err());
    }

    #[test]
    fn resolve_flutter_exe_in_dir_prefers_freeton_vpn_then_legacy_name() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("freeton-shell-test-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(resolve_flutter_exe_in_dir(&dir), None);

        let legacy = dir.join("freeton_flutter.exe");
        std::fs::write(&legacy, b"legacy").unwrap();
        assert_eq!(resolve_flutter_exe_in_dir(&dir).as_deref(), Some(legacy.as_path()));

        let packaged = dir.join("FreetonVPN.exe");
        std::fs::write(&packaged, b"packaged").unwrap();
        assert_eq!(resolve_flutter_exe_in_dir(&dir).as_deref(), Some(packaged.as_path()));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
