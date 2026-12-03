//! The listening server: dual signaling, admission and batch I/O.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::SystemTime;

use nethernet_tokio::{
    AcceptedSession, ConnectionConfig, HttpServerConfig, HttpSignalingServer, LanSignaling,
    NetherError, NetherServer, SdpIdentity, ServerData, ServerIdentity, Timeouts,
};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::config::{Config, IdentitySource};
use crate::error::{Error, Result};
use crate::peer::Peer;

/// A bound server advertising on HTTP signaling and, optionally, LAN discovery.
///
/// Upstream runs one listener per signaler, so a server that should appear both
/// in the LAN list and on a known address needs two. The wrapper starts both,
/// merges their accepted sessions into one queue and keeps their advertised
/// status in sync.
pub struct Server {
    incoming: mpsc::Receiver<AcceptedSession>,
    cancel: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
    targets: Vec<StatusTarget>,
    nonce: String,
    network_id: u64,
    http_addr: SocketAddr,
    max_players: usize,
    active: Arc<AtomicUsize>,
}

enum StatusTarget {
    Http(Arc<HttpSignalingServer>),
    Lan(Arc<LanSignaling>),
}

impl StatusTarget {
    fn set(&self, data: &ServerData) {
        match self {
            Self::Http(server) => server.set_server_data(data.clone()),
            Self::Lan(signaling) => signaling.set_server_data(data.clone()),
        }
    }
}

impl Server {
    /// Binds the configured signalers and starts accepting.
    pub async fn bind(config: Config) -> Result<Self> {
        config.validate()?;

        let network_id = match config.network_id {
            Some(id) => id,
            None => random_u64()?,
        };
        let nonce = random_nonce()?;
        let identity = load_identity(&config).await?;

        let tls = match &config.tls {
            Some(paths) => Some(
                nethernet_tokio::util::tls::from_pem(&paths.cert_pem, &paths.key_pem)
                    .await
                    .map_err(|error| Error::Tls(error.to_string()))?,
            ),
            None => None,
        };

        let http_config = HttpServerConfig {
            network_id: network_id.to_string(),
            tls,
            establish_timeout: config.establish_timeout,
            ..HttpServerConfig::default()
        };
        let http = Arc::new(
            HttpSignalingServer::bind(config.bind, http_config)
                .await
                .map_err(Error::from)?,
        );
        let http_addr = http.local_addr();

        let connection = ConnectionConfig {
            identity: Some(identity),
            max_incoming_message_bytes: config.max_batch_bytes,
            max_sessions: config.max_players.saturating_add(8),
            timeouts: Timeouts {
                start: config.establish_timeout,
                ..Timeouts::default()
            },
            ..ConnectionConfig::default()
        };

        let capacity = config.max_players.saturating_mul(2).saturating_add(4);
        let (tx, incoming) = mpsc::channel(capacity);
        let cancel = CancellationToken::new();
        let mut tasks = Vec::new();
        let mut targets = Vec::new();

        let http_listener = NetherServer::bind_with(http.clone(), connection.clone())
            .await
            .map_err(Error::from)?;
        tasks.push(tokio::spawn(listen(
            "http",
            http_listener,
            tx.clone(),
            cancel.clone(),
        )));
        targets.push(StatusTarget::Http(http));

        if let Some(addr) = config.discovery {
            let lan = Arc::new(
                LanSignaling::new(network_id, addr)
                    .await
                    .map_err(Error::from)?,
            );
            let lan_listener = NetherServer::bind_with(lan.clone(), connection)
                .await
                .map_err(Error::from)?;
            tasks.push(tokio::spawn(listen(
                "lan",
                lan_listener,
                tx.clone(),
                cancel.clone(),
            )));
            targets.push(StatusTarget::Lan(lan));
        }
        drop(tx);

        let server = Self {
            incoming,
            cancel,
            tasks,
            targets,
            nonce,
            network_id,
            http_addr,
            max_players: config.max_players,
            active: Arc::new(AtomicUsize::new(0)),
        };

        let mut status = config.status;
        if status.max_player_count <= 0 {
            status.max_player_count = config.max_players as i32;
        }
        server.set_status(status);

        Ok(server)
    }

    /// Waits for the next fully established peer.
    ///
    /// Returns `Ok(None)` once every listener has stopped. Peers beyond
    /// `max_players` are closed immediately and never surfaced.
    pub async fn accept(&mut self) -> Result<Option<Peer>> {
        while let Some(accepted) = self.incoming.recv().await {
            if self.active.load(Ordering::Acquire) >= self.max_players {
                tracing::warn!(
                    max_players = self.max_players,
                    "refusing connection: server is full"
                );
                let AcceptedSession { session, .. } = accepted;
                drop(session.close());
                continue;
            }
            return Ok(Some(Peer::new(accepted, Arc::clone(&self.active))));
        }
        Ok(None)
    }

    /// Replaces the advertised status on every signaling source.
    ///
    /// `session_id`, `transport_layer` and `connection_type` are transport
    /// fields and are always overwritten by the wrapper.
    pub fn set_status(&self, mut status: ServerData) {
        status.session_id.clone_from(&self.nonce);
        status.transport_layer = 2;
        status.connection_type = 4;
        for target in &self.targets {
            target.set(&status);
        }
    }

    /// Numeric network id clients use to address this server.
    pub fn network_id(&self) -> u64 {
        self.network_id
    }

    /// Hex nonce clients echo in their connection request.
    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    /// Address the HTTP signaling listener is bound to.
    pub fn http_addr(&self) -> SocketAddr {
        self.http_addr
    }

    /// Number of peers currently holding a slot.
    pub fn active_players(&self) -> usize {
        self.active.load(Ordering::Acquire)
    }

    /// Stops accepting and closes every listener.
    pub async fn close(mut self) {
        self.cancel.cancel();
        for task in self.tasks.drain(..) {
            let _ = task.await;
        }
        self.targets.clear();
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.cancel.cancel();
        for task in &self.tasks {
            task.abort();
        }
    }
}

async fn load_identity(config: &Config) -> Result<Arc<dyn SdpIdentity>> {
    match &config.identity {
        IdentitySource::Generate { domain } => Ok(Arc::new(
            ServerIdentity::generate(domain.clone(), SystemTime::now())
                .map_err(|error| Error::Identity(error.to_string()))?,
        )),
        IdentitySource::File { path, domain } => Ok(Arc::new(
            nethernet_tokio::util::identity::from_pem_or_create(path, domain.clone())
                .await
                .map_err(|error| Error::Identity(error.to_string()))?,
        )),
    }
}

async fn listen(
    source: &'static str,
    mut listener: NetherServer,
    tx: mpsc::Sender<AcceptedSession>,
    cancel: CancellationToken,
) {
    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => break,
            result = listener.accept() => match result {
                Ok(session) => {
                    let sent = tokio::select! {
                        biased;
                        _ = cancel.cancelled() => break,
                        sent = tx.send(session) => sent,
                    };
                    if sent.is_err() {
                        break;
                    }
                }
                Err(NetherError::ConnectionClosed) => break,
                Err(error) => {
                    tracing::warn!(source, error = %error, "accept failed");
                }
            }
        }
    }
}

fn random_u64() -> Result<u64> {
    getrandom::u64().map_err(|error| Error::Random(error.to_string()))
}

fn random_nonce() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| Error::Random(error.to_string()))?;
    let mut nonce = String::with_capacity(32);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(nonce, "{byte:02x}");
    }
    Ok(nonce)
}
