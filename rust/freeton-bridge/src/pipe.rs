use std::io;
use std::os::windows::io::{FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle};
use std::time::{Duration, Instant};

use freeton_core::wg::{ServiceRequest, ServiceResponse, SERVICE_PIPE_NAME};
pub use freeton_engine::host::{PipeError, PipeFuture, PipeTransport};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::NamedPipeClient;

const MAX_IPC_RESPONSE_BYTES: usize = 256 * 1024;

pub struct NamedPipeTransport {
    pipe_name: String,
}

impl Default for NamedPipeTransport {
    fn default() -> Self {
        Self {
            pipe_name: SERVICE_PIPE_NAME.to_owned(),
        }
    }
}

impl NamedPipeTransport {
    fn try_open_pipe_once(
        wide_name: &[u16],
        past_deadline: bool,
    ) -> Result<Option<NamedPipeClient>, PipeError> {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::ERROR_PIPE_BUSY;
        use windows::Win32::Storage::FileSystem::{
            CreateFileW, FILE_FLAG_OVERLAPPED, FILE_READ_DATA, FILE_SHARE_MODE, FILE_WRITE_DATA,
            OPEN_EXISTING, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT,
        };

        let access = FILE_READ_DATA.0 | FILE_WRITE_DATA.0;
        let flags = FILE_FLAG_OVERLAPPED | SECURITY_IDENTIFICATION | SECURITY_SQOS_PRESENT;
        let res = unsafe {
            CreateFileW(
                PCWSTR(wide_name.as_ptr()),
                access,
                FILE_SHARE_MODE(0),
                None,
                OPEN_EXISTING,
                flags,
                None,
            )
        };
        match res {
            Ok(handle) => {
                if handle.is_invalid() {
                    return Err(PipeError::Io(
                        "CreateFileW returned an invalid pipe handle".to_owned(),
                    ));
                }
                // SAFETY: `CreateFileW` returned an exclusive valid Win32 handle.
                let owned = unsafe { OwnedHandle::from_raw_handle(handle.0 as RawHandle) };
                // SAFETY: Running inside Tokio I/O runtime with `FILE_FLAG_OVERLAPPED`.
                let client = unsafe { NamedPipeClient::from_raw_handle(owned.into_raw_handle()) }
                    .map_err(|e| PipeError::Io(e.to_string()))?;
                Ok(Some(client))
            }
            Err(err) => {
                let hresult = err.code().0 as u32;
                let os_err = if (hresult & 0xFFFF_0000) == 0x8007_0000 {
                    io::Error::from_raw_os_error((hresult & 0xFFFF) as i32)
                } else {
                    io::Error::other(err.to_string())
                };
                if os_err.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) {
                    if !past_deadline {
                        return Ok(None);
                    }
                    return Err(PipeError::Unavailable(os_err.to_string()));
                }
                if matches!(
                    os_err.kind(),
                    io::ErrorKind::NotFound
                        | io::ErrorKind::PermissionDenied
                        | io::ErrorKind::ConnectionRefused
                ) {
                    return Err(PipeError::Unavailable(os_err.to_string()));
                }
                Err(PipeError::Io(os_err.to_string()))
            }
        }
    }

    async fn open_named_pipe_client(
        pipe_name: &str,
        timeout: Duration,
    ) -> Result<NamedPipeClient, PipeError> {
        let wide_name: Vec<u16> = pipe_name.encode_utf16().chain(Some(0)).collect();
        let open_deadline = Instant::now() + timeout.min(Duration::from_secs(2));
        loop {
            let past_deadline = Instant::now() >= open_deadline;
            if let Some(client) = Self::try_open_pipe_once(&wide_name, past_deadline)? {
                return Ok(client);
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }
}

async fn frame_ipc_exchange(
    client: NamedPipeClient,
    req: &ServiceRequest,
) -> Result<ServiceResponse, PipeError> {
    let mut payload = serde_json::to_string(req).map_err(|e| PipeError::Protocol(e.to_string()))?;
    payload.push('\n');

    let (read_half, mut write_half) = tokio::io::split(client);
    write_half
        .write_all(payload.as_bytes())
        .await
        .map_err(|e| PipeError::Io(e.to_string()))?;
    write_half
        .flush()
        .await
        .map_err(|e| PipeError::Io(e.to_string()))?;

    let mut reader = BufReader::new(read_half);
    let mut buf = Vec::with_capacity(256);
    loop {
        let available = reader
            .fill_buf()
            .await
            .map_err(|e| PipeError::Io(e.to_string()))?;
        if available.is_empty() {
            if buf.is_empty() {
                return Err(PipeError::Io(
                    "Named pipe closed before response arrived".to_owned(),
                ));
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if buf.len() + take > MAX_IPC_RESPONSE_BYTES {
                return Err(PipeError::Protocol(
                    "IPC response exceeds maximum allowed size".to_owned(),
                ));
            }
            buf.extend_from_slice(&available[..take]);
            reader.consume(take);
            break;
        }
        if buf.len() + available.len() > MAX_IPC_RESPONSE_BYTES {
            return Err(PipeError::Protocol(
                "IPC response exceeds maximum allowed size".to_owned(),
            ));
        }
        buf.extend_from_slice(available);
        let len = available.len();
        reader.consume(len);
    }

    let text = String::from_utf8(buf).map_err(|e| PipeError::Protocol(e.to_string()))?;
    serde_json::from_str::<ServiceResponse>(text.trim())
        .map_err(|e| PipeError::Protocol(e.to_string()))
}

impl PipeTransport for NamedPipeTransport {
    fn send_request<'a>(
        &'a self,
        req: &'a ServiceRequest,
        timeout: Duration,
    ) -> PipeFuture<'a, Result<ServiceResponse, PipeError>> {
        let pipe_name = self.pipe_name.clone();
        let req_owned = req.clone();
        Box::pin(async move {
            let started = Instant::now();
            let client = Self::open_named_pipe_client(&pipe_name, timeout).await?;
            let remaining = timeout
                .saturating_sub(started.elapsed())
                .max(Duration::from_millis(50));
            match tokio::time::timeout(remaining, frame_ipc_exchange(client, &req_owned)).await {
                Ok(res) => res,
                Err(_) => Err(PipeError::Io(
                    "Hết thời gian chờ phản hồi từ FreetonVPNService.".to_owned(),
                )),
            }
        })
    }
}
