pub mod android_host;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use android_host::{
    AndroidCredentialStore, AndroidHostCallbacks, AndroidPlatformHost, AndroidTunnelDriver,
};
use freeton_core::wg::TunnelHealthState;
use freeton_engine::protocol::TunnelStatePayload;
use freeton_engine::{handle_command_with_ticket, BridgeCommand, BridgeEvent, EngineState};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

/// Pure-Rust Android bridge runtime managing Tokio execution and `EngineState`.
pub struct AndroidBridgeRuntime {
    runtime: Runtime,
    state: Arc<EngineState>,
    event_tx: mpsc::UnboundedSender<BridgeEvent>,
    callbacks: Arc<dyn AndroidHostCallbacks>,
}

impl AndroidBridgeRuntime {
    pub fn start(
        callbacks: Arc<dyn AndroidHostCallbacks>,
        cache_dir: PathBuf,
    ) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("freeton-android")
            .build()
            .map_err(|e| format!("Không khởi tạo được runtime nền: {e}"))?;

        let store = Arc::new(AndroidCredentialStore::new(Arc::clone(&callbacks)));
        let pipe = Arc::new(AndroidTunnelDriver::new(Arc::clone(&callbacks)));
        let host = Arc::new(AndroidPlatformHost::new(
            Arc::clone(&callbacks),
            cache_dir.clone(),
        ));
        let server_cache_path = cache_dir.join("servers_cache.json");
        let state = Arc::new(EngineState::new(store, pipe, host, server_cache_path));

        let (event_tx, mut event_rx) = mpsc::unbounded_channel::<BridgeEvent>();
        state.set_event_tx(event_tx.clone());

        let cb_emit = Arc::clone(&callbacks);
        runtime.spawn(async move {
            while let Some(ev) = event_rx.recv().await {
                if let Ok(json) = serde_json::to_string(&ev) {
                    cb_emit.on_bridge_event(&json);
                }
            }
        });

        Ok(Self {
            runtime,
            state,
            event_tx,
            callbacks,
        })
    }

    pub fn send_command_json(&self, command_json: &str) -> Result<(), String> {
        let cmd: BridgeCommand = serde_json::from_str(command_json)
            .map_err(|e| format!("Lệnh JSON không hợp lệ: {e}"))?;
        let ticket = self.state.prepare_command(&cmd);
        let state = Arc::clone(&self.state);
        let tx = self.event_tx.clone();
        self.runtime.spawn(async move {
            handle_command_with_ticket(&state, cmd, ticket, &mut |ev| {
                let _ = tx.send(ev);
            })
            .await;
        });
        Ok(())
    }

    pub fn notify_tunnel_state_json(&self, state_json: &str) -> Result<(), String> {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(state_json) {
            if val.get("type").and_then(|v| v.as_str()) == Some("error") {
                let message = val
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Đã xảy ra lỗi VPN trên Android.")
                    .to_owned();
                let command = val
                    .get("command")
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                let _ = self.event_tx.send(BridgeEvent::Error { command, message });
                return Ok(());
            }
        }
        if let Ok(health) = serde_json::from_str::<TunnelHealthState>(state_json) {
            let payload = TunnelStatePayload::from_health_state(&health, None);
            let _ = self.event_tx.send(BridgeEvent::TunnelState(payload));
            return Ok(());
        }
        let payload: TunnelStatePayload = serde_json::from_str(state_json)
            .map_err(|e| format!("Trạng thái tunnel JSON không hợp lệ: {e}"))?;
        let _ = self.event_tx.send(BridgeEvent::TunnelState(payload));
        Ok(())
    }

    pub fn shutdown(&self) {
        self.state.clear_event_tx();
        self.callbacks.on_bridge_event(
            r#"{"type":"exit_ready","error":null}"#,
        );
    }
}

#[cfg(target_os = "android")]
mod jni_bridge {
    use super::*;
    use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
    use jni::{JNIEnv, JavaVM};

    static RUNTIME: OnceLock<Mutex<Option<AndroidBridgeRuntime>>> = OnceLock::new();

    struct JniCallbacks {
        vm: JavaVM,
        target: GlobalRef,
    }

    impl JniCallbacks {
        fn with_env<R>(&self, f: impl FnOnce(&mut JNIEnv) -> R) -> Result<R, String> {
            let mut env = self
                .vm
                .attach_current_thread()
                .map_err(|e| format!("JNI attach failed: {e}"))?;
            Ok(f(&mut env))
        }

        fn call_string_opt(&self, method: &str, sig: &str, args: &[JValue]) -> Result<Option<String>, String> {
            self.with_env(|env| {
                let obj = env
                    .call_method(&self.target, method, sig, args)
                    .map_err(|e| format!("JNI call {method} failed: {e}"))?
                    .l()
                    .map_err(|e| format!("JNI return {method} invalid: {e}"))?;
                if obj.is_null() {
                    return Ok(None);
                }
                let jstr = JString::from(obj);
                env.get_string(&jstr)
                    .map(|s| Some(s.into()))
                    .map_err(|e| format!("JNI get_string {method} failed: {e}"))
            })?
        }
    }

    impl AndroidHostCallbacks for JniCallbacks {
        fn on_bridge_event(&self, event_json: &str) {
            let _ = self.with_env(|env| {
                if let Ok(js) = env.new_string(event_json) {
                    let _ = env.call_method(
                        &self.target,
                        "onBridgeEvent",
                        "(Ljava/lang/String;)V",
                        &[JValue::Object(&js)],
                    );
                }
            });
        }

        fn cred_get(&self, service: &str, username: &str) -> Result<Option<String>, String> {
            self.with_env(|env| {
                let s = env.new_string(service).map_err(|e| e.to_string())?;
                let u = env.new_string(username).map_err(|e| e.to_string())?;
                let obj = env
                    .call_method(
                        &self.target,
                        "credGet",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&s), JValue::Object(&u)],
                    )
                    .map_err(|e| e.to_string())?
                    .l()
                    .map_err(|e| e.to_string())?;
                if obj.is_null() {
                    return Ok(None);
                }
                let js = JString::from(obj);
                env.get_string(&js)
                    .map(|val| Some(val.into()))
                    .map_err(|e| e.to_string())
            })?
        }

        fn cred_set(&self, service: &str, username: &str, value: &str) -> Result<(), String> {
            let ok = self.with_env(|env| {
                let s = env.new_string(service).map_err(|e| e.to_string())?;
                let u = env.new_string(username).map_err(|e| e.to_string())?;
                let v = env.new_string(value).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "credSet",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(&s), JValue::Object(&u), JValue::Object(&v)],
                )
                .map_err(|e| e.to_string())?
                .z()
                .map_err(|e| e.to_string())
            })??;
            if ok {
                Ok(())
            } else {
                Err("Android Keystore không thể lưu thông tin đăng nhập.".to_owned())
            }
        }

        fn cred_delete(&self, service: &str, username: &str) -> Result<(), String> {
            let _ = self.with_env(|env| {
                let s = env.new_string(service).map_err(|e| e.to_string())?;
                let u = env.new_string(username).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "credDelete",
                    "(Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(&s), JValue::Object(&u)],
                )
                .map_err(|e| e.to_string())?
                .z()
                .map_err(|e| e.to_string())
            })??;
            Ok(())
        }

        fn tunnel_connect(&self, spec_json: &str) -> Result<String, String> {
            self.with_env(|env| {
                let s = env.new_string(spec_json).map_err(|e| e.to_string())?;
                let obj = env
                    .call_method(
                        &self.target,
                        "tunnelConnect",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&s)],
                    )
                    .map_err(|e| e.to_string())?
                    .l()
                    .map_err(|e| e.to_string())?;
                if obj.is_null() {
                    return Ok(r#"{"ok":false,"code":"NULL","message":"No VPN response"}"#.to_owned());
                }
                let js = JString::from(obj);
                env.get_string(&js).map(Into::into).map_err(|e| e.to_string())
            })?
        }

        fn tunnel_disconnect(&self) -> Result<String, String> {
            Ok(self
                .call_string_opt("tunnelDisconnect", "()Ljava/lang/String;", &[])?
                .unwrap_or_else(|| r#"{"ok":true}"#.to_owned()))
        }

        fn tunnel_get_status(&self) -> Result<String, String> {
            Ok(self
                .call_string_opt("tunnelGetStatus", "()Ljava/lang/String;", &[])?
                .unwrap_or_else(|| r#""Disconnected""#.to_owned()))
        }

        fn tunnel_update_state(&self, state_json: &str) -> Result<(), String> {
            self.with_env(|env| {
                let s = env.new_string(state_json).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "tunnelUpdateState",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&s)],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
            })?
        }

        fn solve_captcha(&self, url: &str, token_hint: &str) -> Result<String, String> {
            let res = self.with_env(|env| {
                let u = env.new_string(url).map_err(|e| e.to_string())?;
                let h = env.new_string(token_hint).map_err(|e| e.to_string())?;
                let obj = env
                    .call_method(
                        &self.target,
                        "solveCaptcha",
                        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&u), JValue::Object(&h)],
                    )
                    .map_err(|e| e.to_string())?
                    .l()
                    .map_err(|e| e.to_string())?;
                if obj.is_null() {
                    return Ok(String::new());
                }
                let js = JString::from(obj);
                env.get_string(&js).map(Into::into).map_err(|e| e.to_string())
            })??;
            if res.trim().is_empty() {
                Err("Người dùng đã đóng xác minh CAPTCHA.".to_owned())
            } else {
                Ok(res)
            }
        }

        fn pick_conf_file(&self, kind: &str) -> Result<(), String> {
            self.with_env(|env| {
                let k = env.new_string(kind).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "pickConfFile",
                    "(Ljava/lang/String;)V",
                    &[JValue::Object(&k)],
                )
                .map(|_| ())
                .map_err(|e| e.to_string())
            })?
        }

        fn share_conf_file(&self, filename: &str, content: &str) -> Result<bool, String> {
            self.with_env(|env| {
                let f = env.new_string(filename).map_err(|e| e.to_string())?;
                let c = env.new_string(content).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "shareConfFile",
                    "(Ljava/lang/String;Ljava/lang/String;)Z",
                    &[JValue::Object(&f), JValue::Object(&c)],
                )
                .map_err(|e| e.to_string())?
                .z()
                .map_err(|e| e.to_string())
            })?
        }

        fn open_url(&self, url: &str) -> Result<bool, String> {
            self.with_env(|env| {
                let u = env.new_string(url).map_err(|e| e.to_string())?;
                env.call_method(
                    &self.target,
                    "openUrl",
                    "(Ljava/lang/String;)Z",
                    &[JValue::Object(&u)],
                )
                .map_err(|e| e.to_string())?
                .z()
                .map_err(|e| e.to_string())
            })?
        }

        fn install_apk(&self, apk_path: &str) -> Result<(), String> {
            let err_opt = self.with_env(|env| {
                let p = env.new_string(apk_path).map_err(|e| e.to_string())?;
                let obj = env
                    .call_method(
                        &self.target,
                        "installApk",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                        &[JValue::Object(&p)],
                    )
                    .map_err(|e| e.to_string())?
                    .l()
                    .map_err(|e| e.to_string())?;
                if obj.is_null() {
                    return Ok(None);
                }
                let js = JString::from(obj);
                env.get_string(&js)
                    .map(|s| Some(String::from(s)))
                    .map_err(|e| e.to_string())
            })??;
            match err_opt {
                Some(msg) if !msg.trim().is_empty() => Err(msg),
                _ => Ok(()),
            }
        }

        fn get_system_accent_color(&self) -> Option<[u8; 3]> {
            let val = self
                .with_env(|env| {
                    env.call_method(&self.target, "getSystemAccentColor", "()I", &[])
                        .ok()?
                        .i()
                        .ok()
                })
                .ok()??;
            if val < 0 {
                return None;
            }
            Some([
                ((val >> 16) & 0xFF) as u8,
                ((val >> 8) & 0xFF) as u8,
                (val & 0xFF) as u8,
            ])
        }

        fn get_device_country_code(&self) -> Option<String> {
            self.call_string_opt("getDeviceCountryCode", "()Ljava/lang/String;", &[])
                .ok()
                .flatten()
        }
    }

    fn runtime_slot() -> &'static Mutex<Option<AndroidBridgeRuntime>> {
        RUNTIME.get_or_init(|| Mutex::new(None))
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_freeton_vpn_bridge_FreetonNativeBridge_nativeInit(
        mut env: JNIEnv,
        _class: JClass,
        callback: JObject,
        cache_dir: JString,
        _platform_tag: JString,
    ) -> i32 {
        let Ok(vm) = env.get_java_vm() else {
            return -1;
        };
        let Ok(target) = env.new_global_ref(callback) else {
            return -2;
        };
        let Ok(cache_dir_str) = env.get_string(&cache_dir) else {
            return -3;
        };
        let cache_path = PathBuf::from(String::from(cache_dir_str));
        let callbacks = Arc::new(JniCallbacks { vm, target });
        match AndroidBridgeRuntime::start(callbacks, cache_path) {
            Ok(rt) => {
                *runtime_slot().lock().expect("runtime slot") = Some(rt);
                0
            }
            Err(_) => -4,
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_freeton_vpn_bridge_FreetonNativeBridge_nativeSendCommand(
        mut env: JNIEnv,
        _class: JClass,
        command_json: JString,
    ) -> i32 {
        let Ok(cmd_str) = env.get_string(&command_json) else {
            return -1;
        };
        let cmd_owned: String = cmd_str.into();
        let guard = runtime_slot().lock().expect("runtime slot");
        let Some(ref rt) = *guard else {
            return -2;
        };
        if rt.send_command_json(&cmd_owned).is_ok() {
            0
        } else {
            -3
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_freeton_vpn_bridge_FreetonNativeBridge_nativeNotifyTunnelState(
        mut env: JNIEnv,
        _class: JClass,
        state_json: JString,
    ) -> i32 {
        let Ok(state_str) = env.get_string(&state_json) else {
            return -1;
        };
        let state_owned: String = state_str.into();
        let guard = runtime_slot().lock().expect("runtime slot");
        let Some(ref rt) = *guard else {
            return -2;
        };
        if rt.notify_tunnel_state_json(&state_owned).is_ok() {
            0
        } else {
            -3
        }
    }

    #[no_mangle]
    pub extern "system" fn Java_dev_freeton_vpn_bridge_FreetonNativeBridge_nativeShutdown(
        _env: JNIEnv,
        _class: JClass,
    ) {
        if let Some(rt) = runtime_slot().lock().expect("runtime slot").take() {
            rt.shutdown();
        }
    }
}

#[allow(dead_code)]
fn _keep_unused_imports_quiet() {
    let _ = (Mutex::new(()), OnceLock::<()>::new());
}
