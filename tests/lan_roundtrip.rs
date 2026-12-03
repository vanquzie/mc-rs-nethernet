//! A real LAN handshake: discovery, ICE/DTLS/SCTP, then batches both ways.

use std::net::SocketAddr;
use std::time::Duration;

use mc_rs_nethernet::{Config, IdentitySource, Server, ServerData};
use nethernet_tokio::signaling::lan::LanConfig;
use nethernet_tokio::{LanSignaling, NetherClient};

const DISCOVERY_PORT: u16 = 7575;
const NETWORK_ID: u64 = 4242;

fn lan_config() -> LanConfig {
    LanConfig {
        discovery_port: DISCOVERY_PORT,
        broadcast_interval: Duration::from_millis(200),
        ..LanConfig::default()
    }
}

#[ignore = "needs broadcast loopback (works on Windows, not in CI containers)"]
#[tokio::test(flavor = "multi_thread")]
async fn lan_peer_exchanges_batches() {
    let mut status = ServerData::new("Lan Test".into(), "world".into());
    status.protocol_version = 2225;
    status.game_version = "1.26.60".into();
    status.player_count = 0;
    status.flag_a = false;
    status.flag_b = true;

    let mut server = Server::bind(Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        discovery: Some(format!("0.0.0.0:{DISCOVERY_PORT}").parse().unwrap()),
        network_id: Some(NETWORK_ID),
        status,
        identity: IdentitySource::Generate {
            domain: "test".into(),
        },
        ..Config::default()
    })
    .await
    .unwrap();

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

    let client_signaling = LanSignaling::with_config(
        5678,
        "0.0.0.0:0".parse::<SocketAddr>().unwrap(),
        lan_config(),
    )
    .await
    .unwrap();

    tokio::time::timeout(Duration::from_secs(10), async {
        while client_signaling.discover().await.is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("server was not discovered");

    let discovered = client_signaling.discover().await;
    assert_eq!(discovered[&NETWORK_ID].server_name, "Lan Test");
    assert_eq!(discovered[&NETWORK_ID].protocol_version, 2225);

    let mut client = tokio::time::timeout(
        Duration::from_secs(20),
        NetherClient::connect(client_signaling, NETWORK_ID.to_string()),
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
