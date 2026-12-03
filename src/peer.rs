//! An accepted peer and its batch-oriented I/O.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytes::Bytes;
use nethernet_tokio::{
    AcceptedSession, NetherError, PlayerInfo, Session, SessionReceiver, SessionSender,
};

/// A cloneable outbound handle for a peer.
///
/// [`Peer::recv`] takes `&mut self`, so a task that keeps reading cannot also
/// keep the peer to send. A handle lets a second task send while the first
/// drains the receiver; ordering is still preserved by the underlying channel.
#[derive(Clone)]
pub struct SendHandle {
    inner: SessionSender,
}

impl SendHandle {
    /// Sends one complete batch.
    pub async fn send(&self, batch: Bytes) -> Result<()> {
        self.inner.send(batch).await.map_err(Into::into)
    }

    /// Requests session closure.
    pub fn close(&self) {
        self.inner.start_close();
    }
}

impl std::fmt::Debug for SendHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendHandle").finish_non_exhaustive()
    }
}

use crate::error::Result;

/// A connected peer.
///
/// Messages are complete Bedrock batches: no RakNet framing, no application
/// encryption. The wrapper never inspects or buffers their contents.
pub struct Peer {
    session: Session,
    sender: SessionSender,
    reliable: SessionReceiver,
    _active: ActiveGuard,
}

impl Peer {
    pub(crate) fn new(accepted: AcceptedSession, active: Arc<AtomicUsize>) -> Self {
        let AcceptedSession {
            session, reliable, ..
        } = accepted;
        let sender = session.sender();
        Self {
            session,
            sender,
            reliable,
            _active: ActiveGuard(active),
        }
    }

    /// Receives the next batch.
    ///
    /// Returns `Ok(None)` after an orderly close.
    pub async fn recv(&mut self) -> Result<Option<Bytes>> {
        match self.reliable.recv().await {
            Ok(message) => Ok(message),
            Err(NetherError::ConnectionClosed) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Sends one complete batch.
    ///
    /// `&self` makes this safe from several tasks; the underlying channel keeps
    /// order. There is no implicit buffering or splitting.
    pub async fn send(&self, batch: Bytes) -> Result<()> {
        self.sender.send(batch).await.map_err(Into::into)
    }

    /// Returns a cloneable outbound handle, usable while the peer is read.
    pub fn send_handle(&self) -> SendHandle {
        SendHandle {
            inner: self.sender.clone(),
        }
    }

    /// Identity the peer presented during signaling, when it signed its offer.
    pub async fn player(&self) -> Option<Arc<PlayerInfo>> {
        self.session.player().await
    }

    /// Best-effort media address of the peer, once ICE has selected one.
    pub async fn remote_addr(&self) -> Option<SocketAddr> {
        self.session.remote_addr().await.socket_addr
    }

    /// Requests closure and releases the peer slot.
    pub async fn close(self) {
        let Self {
            session, sender, ..
        } = self;
        sender.start_close();
        drop(session.close());
    }
}

impl std::fmt::Debug for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Peer").finish_non_exhaustive()
    }
}

struct ActiveGuard(Arc<AtomicUsize>);

impl Drop for ActiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
