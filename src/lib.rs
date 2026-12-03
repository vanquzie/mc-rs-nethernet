//! NetherNet transport for Minecraft: Bedrock Edition servers.
//!
//! Since 1.26.60 the Bedrock client no longer speaks RakNet: it discovers a
//! host on UDP 7551, fetches `GET /v1/join` over TCP, then negotiates a WebRTC
//! session. This crate wraps [`nethernet_tokio`] with the few policies a game
//! server needs, and exposes complete Bedrock batches:
//!
//! - one [`Server`] advertising over **HTTP signaling** and, optionally,
//!   **LAN discovery**, with a single [`Server::accept`] queue;
//! - a cross-source player cap;
//! - [`Peer::recv`] / [`Peer::send`] carrying one complete batch per call,
//!   with no RakNet framing and no application-layer encryption.
//!
//! # Example
//!
//! ```no_run
//! use mc_rs_nethernet::{Config, Server, ServerData};
//!
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! let mut status = ServerData::new("My Server".into(), "world".into());
//! status.protocol_version = 2225;
//! status.game_version = "1.26.60".into();
//! status.player_count = 0;
//! status.flag_a = false; // does not accept online (Xbox Live) auth
//! status.flag_b = true; // accepts self-signed (offline/LAN) auth
//!
//! let mut server = Server::bind(Config {
//!     status,
//!     ..Config::default()
//! })
//! .await?;
//!
//! while let Some(mut peer) = server.accept().await? {
//!     tokio::spawn(async move {
//!         while let Ok(Some(batch)) = peer.recv().await {
//!             if peer.send(batch).await.is_err() {
//!                 break;
//!             }
//!         }
//!     });
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Status fields
//!
//! [`ServerData`] is the upstream advertisement record. Three of its fields are
//! transport-owned and always overwritten by [`Server::set_status`]:
//! `session_id` (the hex nonce clients echo), `transport_layer` (2) and
//! `connection_type` (4). `flag_a` means "accepts online auth"; `flag_b` means
//! "accepts self-signed auth". A server that must not depend on Xbox Live
//! should advertise `false`/`true`.
//!
//! # Runtime
//!
//! Every entry point is asynchronous and expects a Tokio runtime.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![deny(rustdoc::broken_intra_doc_links)]

mod config;
mod error;
mod peer;
mod server;

pub use bytes::Bytes;
pub use config::{Config, IdentitySource, TlsPaths};
pub use error::{Error, Result};
pub use nethernet_tokio::{PlayerInfo, ServerData};
pub use peer::{Peer, SendHandle};
pub use server::Server;
