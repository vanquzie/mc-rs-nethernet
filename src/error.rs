//! Error type for the wrapper.

use nethernet_tokio::NetherError;

/// Errors returned by `mc-rs-nethernet`.
///
/// Upstream diagnostics are kept as text so that a failed connection can be
/// understood from the server log without exposing upstream types in the API.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Binding or socket I/O failure.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Invalid configuration supplied by the caller.
    #[error("invalid configuration: {0}")]
    Config(&'static str),

    /// The operating system random source failed.
    #[error("random source error: {0}")]
    Random(String),

    /// Loading or generating the server identity failed.
    #[error("identity error: {0}")]
    Identity(String),

    /// Loading the signaling TLS certificate/key failed.
    #[error("TLS configuration error: {0}")]
    Tls(String),

    /// Signaling, SDP or handshake failure.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// ICE, DTLS or SCTP failure.
    #[error("transport error: {0}")]
    Transport(String),

    /// A batch exceeded the configured incoming limit.
    #[error("message of {0} bytes exceeds the configured limit")]
    MessageTooLarge(usize),

    /// The operation did not complete before its deadline.
    #[error("operation timed out")]
    Timeout,

    /// The server or the peer is closed.
    #[error("connection closed")]
    Closed,
}

impl From<NetherError> for Error {
    fn from(error: NetherError) -> Self {
        match error {
            NetherError::Io(error) => Error::Io(error),
            NetherError::Timeout => Error::Timeout,
            NetherError::Cancelled | NetherError::ConnectionClosed => Error::Closed,
            NetherError::IdentityRequired => {
                Error::Identity("signaling requires a server identity".to_string())
            }
            NetherError::Identity(error) => Error::Identity(error.to_string()),
            NetherError::MessageSizeExceeded(size) => Error::MessageTooLarge(size),
            NetherError::Protocol(error) => Error::Protocol(error.to_string()),
            NetherError::Signaling(error) => Error::Protocol(error.to_string()),
            NetherError::Status(error) => Error::Protocol(error.to_string()),
            NetherError::Admission(error) => Error::Transport(error.to_string()),
            NetherError::Ice(error) => Error::Transport(error),
            NetherError::Dtls(error) => Error::Transport(error),
            NetherError::Sctp(error) => Error::Transport(error),
            NetherError::DataChannel(error) => Error::Transport(error),
            other => Error::Transport(other.to_string()),
        }
    }
}

/// Convenience result alias.
pub type Result<T, E = Error> = std::result::Result<T, E>;
