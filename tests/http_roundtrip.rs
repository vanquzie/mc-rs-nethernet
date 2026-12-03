//! The HTTP signaling path: status probe, offer/answer, then batches.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use mc_rs_nethernet::{Config, IdentitySource, Server, ServerData};
use nethernet_tokio::{ConnectionConfig, HttpSignaling, NetherClient, ServerIdentity};

async fn bind_server() -> Server {
    let mut status = ServerData::new("Http Test".into(), "world".into());
    status.protocol_version = 2225;
    status.game_version = "1.26.60".into();
    status.player_count = 0;
    status.flag_a = false;
    status.flag_b = true;

    // Upstream's HTTP roundtrip does not establish over loopback on Windows:
    // each side gathers only its own interface, so candidates are unreachable.
    // Bind on the machine's outbound interface instead.
    Server::bind(Config {
        bind: SocketAddr::from((local_ip(), 0)),
        discovery: None,
        network_id: Some(99),
        status,
        identity: IdentitySource::Generate {
            domain: "test".into(),
        },
        ..Config::default()
    })
    .await
    .unwrap()
}

fn local_ip() -> IpAddr {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").expect("bind probe socket");
    socket.connect("8.8.8.8:80").expect("connect probe socket");
    socket.local_addr().expect("probe local address").ip()
}

#[tokio::test(flavor = "multi_thread")]
async fn http_peer_exchanges_batches() {
    let mut server = bind_server().await;
    let url = format!("http://{}", server.http_addr());

    tokio::spawn(async move {
        while let Ok(Some(mut peer)) = server.accept().await {
            tokio::spawn(async move {
                while let Ok(Some(batch)) = peer.recv().await {
                    if peer.send(batch).await.is_err() {
                        break;
                    }
                }
            });
        }
    });

    let signaling = HttpSignaling::new("http-test-client".into()).unwrap();
    let client_config = ConnectionConfig {
        identity: Some(Arc::new(
            ServerIdentity::generate("client", SystemTime::now()).unwrap(),
        )),
        attempts: 1,
        ..ConnectionConfig::default()
    };

    let mut client = tokio::time::timeout(
        Duration::from_secs(30),
        NetherClient::connect_with(signaling, url, client_config),
    )
    .await
    .expect("negotiation timed out")
    .expect("negotiation failed");

    client
        .send(bytes::Bytes::from_static(b"hello"))
        .await
        .unwrap();
    let echoed = tokio::time::timeout(Duration::from_secs(10), client.recv())
        .await
        .expect("echo timed out")
        .expect("receive failed")
        .expect("channel closed");
    assert_eq!(&echoed[..], b"hello");

    client.sender().close().await.unwrap();
}
