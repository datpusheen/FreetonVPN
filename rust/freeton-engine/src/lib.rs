pub mod conf;
pub mod handlers;
pub mod host;
pub mod protocol;

pub use conf::{apply_imported_conf, parse_wireguard_conf, validate_https_browser_url, ParsedWireGuardConf};
pub use handlers::{handle_command_with_ticket, BridgeState, ConnectTicket, EngineState};
pub use host::{
    NoopPlatformHost, PipeError, PipeFuture, PipeTransport, PlatformCapabilities, PlatformHost,
    TrayActionKind, TrayVisualState, PIPE_CONNECT_TIMEOUT, PIPE_CONTROL_TIMEOUT,
    PIPE_STATUS_TIMEOUT,
};
pub use protocol::{BridgeCommand, BridgeEvent, GameCatalogMetaPayload, GameProfilePayload};
