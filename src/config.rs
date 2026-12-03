//! Server configuration.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use nethernet_tokio::ServerData;

use crate::error::{Error, Result};

/// Where the persistent SDP signing identity comes from.
#[derive(Debug, Clone)]
pub enum IdentitySource {
    /// Generate an ephemeral key. Development only: clients pin the key, so a
    /// restart makes previous peers distrust the server.
    Generate {
        /// Domain embedded in the generated identity.
        domain: String,
    },
    /// Load a P-384 PEM, creating it on first use.
    File {
        /// Path of the PEM to load or create.
        path: PathBuf,
        /// Domain embedded in a newly created identity.
        domain: String,
    },
}

impl Default for IdentitySource {
    fn default() -> Self {
        Self::File {
            path: PathBuf::from("identity.pem"),
            domain: "self".to_string(),
        }
    }
}

/// HTTPS signaling certificate and key (PEM).
#[derive(Debug, Clone)]
pub struct TlsPaths {
    /// PEM certificate chain served on the signaling port.
    pub cert_pem: PathBuf,
    /// PEM private key matching `cert_pem`.
    pub key_pem: PathBuf,
}

/// Server configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// TCP address for HTTP(S) signaling.
    pub bind: SocketAddr,
    /// UDP address for LAN discovery, or `None` to disable it.
    pub discovery: Option<SocketAddr>,
    /// NetherNet network id, or a random one when `None`.
    pub network_id: Option<u64>,
    /// Status advertised over `GET /v1/join` and LAN discovery. The wrapper
    /// stamps `session_id`, `transport_layer` and `connection_type` itself.
    pub status: ServerData,
    /// SDP signing identity.
    pub identity: IdentitySource,
    /// Enable HTTPS signaling when set.
    pub tls: Option<TlsPaths>,
    /// Budget for transport readiness after an offer.
    pub establish_timeout: Duration,
    /// Maximum number of accepted peers.
    pub max_players: usize,
    /// Maximum incoming batch size, in bytes.
    pub max_batch_bytes: usize,
}

impl Default for Config {
    fn default() -> Self {
        let mut status = ServerData::new(String::new(), String::new());
        status.player_count = 0;
        Self {
            bind: SocketAddr::from(([0, 0, 0, 0], 19132)),
            discovery: Some(SocketAddr::from(([0, 0, 0, 0], 7551))),
            network_id: None,
            status,
            identity: IdentitySource::default(),
            tls: None,
            establish_timeout: Duration::from_secs(60),
            max_players: 8,
            max_batch_bytes: 16 * 1024 * 1024,
        }
    }
}

impl Config {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.discovery.is_some_and(|addr| addr.port() == 0) {
            return Err(Error::Config("discovery port must not be zero"));
        }
        if self.max_players == 0 {
            return Err(Error::Config("max_players must be at least one"));
        }
        if self.max_batch_bytes == 0 {
            return Err(Error::Config("max_batch_bytes must not be zero"));
        }
        if self.establish_timeout.is_zero() {
            return Err(Error::Config("establish_timeout must not be zero"));
        }
        if let IdentitySource::File { path, domain } = &self.identity {
            if path.as_os_str().is_empty() {
                return Err(Error::Config("identity file path must not be empty"));
            }
            if domain.is_empty() {
                return Err(Error::Config("identity domain must not be empty"));
            }
        }
        if let Some(tls) = &self.tls
            && (tls.cert_pem.as_os_str().is_empty() || tls.key_pem.as_os_str().is_empty())
        {
            return Err(Error::Config("TLS certificate and key paths are required"));
        }
        Ok(())
    }
}
