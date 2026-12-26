use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use freeton_core::api::HumanVerificationChallenge;
use freeton_core::game_catalog::GamePlatformTag;
use freeton_core::storage::{CredentialStore, StorageError};
use freeton_core::wg::{ServiceRequest, ServiceResponse, TunnelHealthState};
use freeton_engine::host::{
    PipeError, PipeFuture, PipeTransport, PlatformCapabilities, PlatformHost,
};

/// Callback bridge implemented by Kotlin (`NativeHostCallback`) on Android, or mocked in tests.
pub trait AndroidHostCallbacks: Send + Sync {
    fn on_bridge_event(&self, event_json: &str);
    fn cred_get(&self, service: &str, username: &str) -> Result<Option<String>, String>;
    fn cred_set(&self, service: &str, username: &str, value: &str) -> Result<(), String>;
    fn cred_delete(&self, service: &str, username: &str) -> Result<(), String>;
    fn tunnel_connect(&self, spec_json: &str) -> Result<String, String>;
    fn tunnel_disconnect(&self) -> Result<String, String>;
    fn tunnel_get_status(&self) -> Result<String, String>;
    fn tunnel_update_state(&self, state_json: &str) -> Result<(), String>;
    fn solve_captcha(&self, url: &str, token_hint: &str) -> Result<String, String>;
    fn pick_conf_file(&self, kind: &str) -> Result<(), String>;
    fn share_conf_file(&self, filename: &str, content: &str) -> Result<bool, String>;
    fn open_url(&self, url: &str) -> Result<bool, String>;
    fn install_apk(&self, apk_path: &str) -> Result<(), String>;
    fn get_system_accent_color(&self) -> Option<[u8; 3]>;
    fn get_device_country_code(&self) -> Option<String>;
}

/// `CredentialStore` delegating to Android Keystore (`AES-256-GCM`) via JNI callbacks.
pub struct AndroidCredentialStore {
    callbacks: Arc<dyn AndroidHostCallbacks>,
}

impl AndroidCredentialStore {
    pub fn new(callbacks: Arc<dyn AndroidHostCallbacks>) -> Self {
        Self { callbacks }
    }
}

impl CredentialStore for AndroidCredentialStore {
    fn get_password(&self, service: &str, username: &str) -> Result<Option<String>, StorageError> {
        self.callbacks
            .cred_get(service, username)
            .map_err(StorageError::Credential)
    }

    fn set_password(
        &self,
        service: &str,
        username: &str,
        password: &str,
    ) -> Result<(), StorageError> {
        self.callbacks
            .cred_set(service, username, password)
            .map_err(StorageError::Credential)
    }

    fn delete_password(&self, service: &str, username: &str) -> Result<(), StorageError> {
        self.callbacks
            .cred_delete(service, username)
            .map_err(StorageError::Credential)
    }
}

/// `PipeTransport` delegating tunnel control to Android `FreetonVpnService` via JNI callbacks.
pub struct AndroidTunnelDriver {
    callbacks: Arc<dyn AndroidHostCallbacks>,
}

impl AndroidTunnelDriver {
    pub fn new(callbacks: Arc<dyn AndroidHostCallbacks>) -> Self {
        Self { callbacks }
    }

    fn parse_status_response(raw_json: &str) -> Result<ServiceResponse, PipeError> {
        if let Ok(state) = serde_json::from_str::<TunnelHealthState>(raw_json) {
            return Ok(ServiceResponse::Status(state));
        }
        serde_json::from_str::<ServiceResponse>(raw_json)
            .map_err(|e| PipeError::Protocol(format!("Phản hồi trạng thái VPN Android không hợp lệ: {e}")))
    }

    fn parse_control_response(raw_json: &str) -> Result<ServiceResponse, PipeError> {
        if let Ok(resp) = serde_json::from_str::<ServiceResponse>(raw_json) {
            return Ok(resp);
        }
        if let Ok(state) = serde_json::from_str::<TunnelHealthState>(raw_json) {
            return Ok(ServiceResponse::Status(state));
        }
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) {
            if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                return Ok(ServiceResponse::Ok);
            }
            if val.get("ok").and_then(|v| v.as_bool()) == Some(false) {
                let code = val
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("VPN_ERROR")
                    .to_owned();
                let message = val
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Không thể thiết lập kết nối VPN trên Android.")
                    .to_owned();
                return Ok(ServiceResponse::Error { code, message });
            }
        }
        Err(PipeError::Protocol(
            "Phản hồi điều khiển VPN Android không đúng định dạng.".to_owned(),
        ))
    }
}

impl PipeTransport for AndroidTunnelDriver {
    fn send_request<'a>(
        &'a self,
        req: &'a ServiceRequest,
        _timeout: Duration,
    ) -> PipeFuture<'a, Result<ServiceResponse, PipeError>> {
        let cb = Arc::clone(&self.callbacks);
        let req_owned = req.clone();
        Box::pin(async move {
            match req_owned {
                ServiceRequest::Connect(spec) => {
                    let spec_json = serde_json::to_string(&spec)
                        .map_err(|e| PipeError::Protocol(e.to_string()))?;
                    let raw = cb.tunnel_connect(&spec_json).map_err(PipeError::Io)?;
                    Self::parse_control_response(&raw)
                }
                ServiceRequest::Disconnect | ServiceRequest::ShutdownTunnelOnExit => {
                    let raw = cb.tunnel_disconnect().map_err(PipeError::Io)?;
                    Self::parse_control_response(&raw)
                }
                ServiceRequest::Status => {
                    let raw = cb.tunnel_get_status().map_err(PipeError::Io)?;
                    Self::parse_status_response(&raw)
                }
            }
        })
    }
}

/// `PlatformHost` implementation for Android (`mobile` game catalog tag, engine DNS verification).
pub struct AndroidPlatformHost {
    callbacks: Arc<dyn AndroidHostCallbacks>,
    cache_dir: PathBuf,
}

impl AndroidPlatformHost {
    pub fn new(callbacks: Arc<dyn AndroidHostCallbacks>, cache_dir: PathBuf) -> Self {
        Self {
            callbacks,
            cache_dir,
        }
    }
}

impl PlatformHost for AndroidPlatformHost {
    fn platform_id(&self) -> &'static str {
        "android"
    }

    fn game_platform_tag(&self) -> GamePlatformTag {
        GamePlatformTag::Mobile
    }

    fn capabilities(&self) -> PlatformCapabilities {
        PlatformCapabilities::android()
    }

    fn needs_engine_dns_verification(&self) -> bool {
        true
    }

    fn sync_verified_tunnel_state(&self, state: &TunnelHealthState) {
        if let Ok(json) = serde_json::to_string(state) {
            let _ = self.callbacks.tunnel_update_state(&json);
        }
    }

    fn accent_color(&self) -> Option<[u8; 3]> {
        self.callbacks.get_system_accent_color()
    }

    fn geo_country_code(&self) -> Option<String> {
        self.callbacks.get_device_country_code()
    }

    fn solve_captcha(
        &self,
        challenge: HumanVerificationChallenge,
        _timeout: Duration,
    ) -> Result<String, String> {
        let hint = challenge.methods.join(",");
        self.callbacks.solve_captcha(&challenge.url, &hint)
    }

    fn open_https_url(&self, url: &str) -> Result<(), String> {
        let validated = freeton_engine::validate_https_browser_url(url)?;
        if self.callbacks.open_url(&validated)? {
            Ok(())
        } else {
            Err("Không mở được liên kết trên thiết bị Android.".to_owned())
        }
    }

    fn pick_conf_content(&self, _title: &str, kind: &str) -> Result<Option<(String, String)>, String> {
        // Android SAF delivers selected file contents asynchronously via `import_conf_content`.
        self.callbacks.pick_conf_file(kind)?;
        Ok(None)
    }

    fn save_conf_content(
        &self,
        default_filename: &str,
        content: &str,
    ) -> Result<Option<String>, String> {
        if self.callbacks.share_conf_file(default_filename, content)? {
            Ok(Some(default_filename.to_owned()))
        } else {
            Ok(None)
        }
    }

    fn update_download_dir(&self) -> PathBuf {
        self.cache_dir.join("updates")
    }

    fn launch_verified_installer(&self, installer_path: &Path, _args: &str) -> Result<(), String> {
        let path_str = installer_path
            .to_str()
            .ok_or_else(|| "Đường dẫn tệp APK không hợp lệ.".to_owned())?;
        self.callbacks.install_apk(path_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockCallbacks {
        creds: Mutex<HashMap<(String, String), String>>,
        events: Mutex<Vec<String>>,
        next_connect_resp: Mutex<String>,
        next_status_resp: Mutex<String>,
    }

    impl AndroidHostCallbacks for MockCallbacks {
        fn on_bridge_event(&self, event_json: &str) {
            self.events.lock().unwrap().push(event_json.to_owned());
        }
        fn cred_get(&self, service: &str, username: &str) -> Result<Option<String>, String> {
            Ok(self
                .creds
                .lock()
                .unwrap()
                .get(&(service.to_owned(), username.to_owned()))
                .cloned())
        }
        fn cred_set(&self, service: &str, username: &str, value: &str) -> Result<(), String> {
            self.creds
                .lock()
                .unwrap()
                .insert((service.to_owned(), username.to_owned()), value.to_owned());
            Ok(())
        }
        fn cred_delete(&self, service: &str, username: &str) -> Result<(), String> {
            self.creds
                .lock()
                .unwrap()
                .remove(&(service.to_owned(), username.to_owned()));
            Ok(())
        }
        fn tunnel_connect(&self, _spec_json: &str) -> Result<String, String> {
            Ok(self.next_connect_resp.lock().unwrap().clone())
        }
        fn tunnel_disconnect(&self) -> Result<String, String> {
            Ok(r#"{"ok":true}"#.to_owned())
        }
        fn tunnel_get_status(&self) -> Result<String, String> {
            Ok(self.next_status_resp.lock().unwrap().clone())
        }
        fn tunnel_update_state(&self, state_json: &str) -> Result<(), String> {
            self.events.lock().unwrap().push(state_json.to_owned());
            Ok(())
        }
        fn solve_captcha(&self, _url: &str, _token_hint: &str) -> Result<String, String> {
            Ok("tok-123".to_owned())
        }
        fn pick_conf_file(&self, _kind: &str) -> Result<(), String> {
            Ok(())
        }
        fn share_conf_file(&self, _filename: &str, _content: &str) -> Result<bool, String> {
            Ok(true)
        }
        fn open_url(&self, _url: &str) -> Result<bool, String> {
            Ok(true)
        }
        fn install_apk(&self, apk_path: &str) -> Result<(), String> {
            self.events.lock().unwrap().push(apk_path.to_owned());
            Ok(())
        }
        fn get_system_accent_color(&self) -> Option<[u8; 3]> {
            Some([0x80, 0xD5, 0xC6])
        }
        fn get_device_country_code(&self) -> Option<String> {
            Some("VN".to_owned())
        }
    }

    #[test]
    fn android_credential_store_and_host_capabilities() {
        let cb = Arc::new(MockCallbacks::default());
        let store = AndroidCredentialStore::new(cb.clone());
        store.set_password("svc", "user", "val").unwrap();
        assert_eq!(store.get_password("svc", "user").unwrap().as_deref(), Some("val"));
        store.delete_password("svc", "user").unwrap();
        assert_eq!(store.get_password("svc", "user").unwrap(), None);

        let host = AndroidPlatformHost::new(
            cb.clone(),
            PathBuf::from("/data/user/0/dev.freeton.vpn/files"),
        );
        assert_eq!(host.platform_id(), "android");
        assert_eq!(host.game_platform_tag(), GamePlatformTag::Mobile);
        assert!(host.needs_engine_dns_verification());
        assert!(!host.capabilities().windows_startup);
        assert!(!host.capabilities().service_repair);
        assert!(host.capabilities().auto_install_update);
        assert!(host.update_download_dir().ends_with("updates"));
        assert!(host.launch_verified_installer(Path::new("/tmp/test.apk"), "/S").is_ok());
        assert!(cb.events.lock().unwrap().iter().any(|e| e == "/tmp/test.apk"));
        assert!(host.open_https_url("http://insecure.example").is_err());
    }

    #[tokio::test]
    async fn android_tunnel_driver_parses_ok_error_and_status() {
        let cb = Arc::new(MockCallbacks::default());
        *cb.next_status_resp.lock().unwrap() = serde_json::to_string(&TunnelHealthState::Disconnected).unwrap();
        let driver = AndroidTunnelDriver::new(cb.clone());

        let status = driver.send_request(&ServiceRequest::Status, Duration::from_secs(1)).await.unwrap();
        assert!(matches!(status, ServiceResponse::Status(TunnelHealthState::Disconnected)));

        *cb.next_connect_resp.lock().unwrap() =
            r#"{"ok":false,"code":"PERMISSION_DENIED","message":"Chưa cấp quyền VPN"}"#.to_owned();
        let spec = freeton_core::wg::ValidatedTunnelSpec {
            server_name: "SG-FREE#1".into(),
            country: "SG".into(),
            domain: "sg.protonvpn.net".into(),
            entry_ip: "198.51.100.1".into(),
            server_pubkey: "A".repeat(43) + "=",
            private_key: "B".repeat(43) + "=",
            address: "10.2.0.2/32".into(),
            dns: "10.2.0.1".into(),
            port: 51820,
            allowed_ips: "0.0.0.0/0".into(),
            mtu: 1380,
        };
        let denied = driver.send_request(&ServiceRequest::Connect(spec), Duration::from_secs(1)).await.unwrap();
        assert!(matches!(denied, ServiceResponse::Error { code, .. } if code == "PERMISSION_DENIED"));
    }
}
