#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod captcha;
mod pipe;
mod shell;
mod tray;
mod win_host;

use std::future::Future;
use std::io;
use std::sync::Arc;

use freeton_core::storage::{CredentialStore, ServerCacheManager, WindowsCredentialStore};
use freeton_engine::{handle_command_with_ticket, BridgeCommand, BridgeEvent, EngineState, PipeTransport};
use pipe::NamedPipeTransport;
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use win_host::WinPlatformHost;

pub async fn write_ndjson_event<W: AsyncWrite + Unpin>(
    writer: &mut W,
    event: &BridgeEvent,
) -> io::Result<()> {
    let mut line = serde_json::to_string(event)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await
}

pub async fn run_ndjson_loop<R, W, F, Fut>(
    reader: R,
    mut writer: W,
    mut handler: F,
) -> io::Result<()>
where
    R: tokio::io::AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
    F: FnMut(BridgeCommand) -> Fut,
    Fut: Future<Output = Vec<BridgeEvent>>,
{
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<BridgeCommand>(trimmed) {
            Ok(cmd) => {
                for ev in handler(cmd).await {
                    write_ndjson_event(&mut writer, &ev).await?;
                }
            }
            Err(err) => {
                let err_ev = BridgeEvent::Error {
                    command: None,
                    message: format!("Invalid command JSON: {err}"),
                };
                write_ndjson_event(&mut writer, &err_ev).await?;
            }
        }
    }
    Ok(())
}

fn init_stderr_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .try_init();
}

#[tokio::main]
async fn main() -> io::Result<()> {
    init_stderr_tracing();
    let store: Arc<dyn CredentialStore> = Arc::new(WindowsCredentialStore::new());
    let pipe: Arc<dyn PipeTransport> = Arc::new(NamedPipeTransport::default());
    let host = Arc::new(WinPlatformHost::default());
    let cache_path = ServerCacheManager::default_cache_path();
    let state = Arc::new(EngineState::new(store, pipe, host, cache_path));

    let (evt_tx, mut evt_rx) = mpsc::unbounded_channel::<BridgeEvent>();
    state.set_event_tx(evt_tx.clone());

    let writer_handle = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(ev) = evt_rx.recv().await {
            if write_ndjson_event(&mut stdout, &ev).await.is_err() {
                break;
            }
        }
    });

    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<BridgeCommand>(trimmed) {
            Ok(cmd) => {
                let ticket = state.prepare_command(&cmd);
                let st = Arc::clone(&state);
                let tx = evt_tx.clone();
                tokio::spawn(async move {
                    handle_command_with_ticket(&st, cmd, ticket, &mut |ev| {
                        let _ = tx.send(ev);
                    })
                    .await;
                });
            }
            Err(err) => {
                let _ = evt_tx.send(BridgeEvent::Error {
                    command: None,
                    message: format!("Invalid command JSON: {err}"),
                });
            }
        }
    }

    state.shutdown_tray();
    state.clear_event_tx();
    drop(evt_tx);
    let _ = writer_handle.await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run_ndjson_loop;
    use freeton_engine::{BridgeCommand, BridgeEvent};

    #[tokio::test]
    async fn ndjson_loop_emits_error_on_malformed_line_and_continues() {
        let input = b"{not-json}\n{\"type\":\"refresh_status\"}\n";
        let mut out = Vec::new();
        run_ndjson_loop(&input[..], &mut out, |cmd| async move {
            assert!(matches!(cmd, BridgeCommand::RefreshStatus));
            vec![BridgeEvent::ServiceHealth {
                healthy: true,
                error: None,
            }]
        })
        .await
        .unwrap();
        let lines: Vec<&str> = std::str::from_utf8(&out).unwrap().lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains(r#""type":"error""#));
        assert!(lines[1].contains(r#""type":"service_health""#));
    }
}
