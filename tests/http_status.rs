//! The status endpoint is what a client probes before any WebRTC work.

use mc_rs_nethernet::{Config, IdentitySource, Server, ServerData};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

fn test_config(bind: &str) -> Config {
    let mut status = ServerData::new("Test Server".into(), "world".into());
    status.protocol_version = 2225;
    status.game_version = "1.26.60".into();
    status.player_count = 0;
    status.flag_a = false;
    status.flag_b = true;

    Config {
        bind: bind.parse().unwrap(),
        discovery: None,
        status,
        identity: IdentitySource::Generate {
            domain: "test".into(),
        },
        ..Config::default()
    }
}

async fn get_status(addr: std::net::SocketAddr) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /v1/join HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

#[tokio::test]
async fn serves_status_with_caller_values() {
    let server = Server::bind(test_config("127.0.0.1:0")).await.unwrap();
    let response = get_status(server.http_addr()).await;

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("\"name\":\"Test Server\""), "{response}");
    assert!(response.contains("\"protocol\":2225"), "{response}");
    assert!(response.contains("\"version\":\"1.26.60\""), "{response}");
    assert!(response.contains("\"maxPlayers\":8"), "{response}");

    server.close().await;
}

#[tokio::test]
async fn status_updates_are_served() {
    let server = Server::bind(test_config("127.0.0.1:0")).await.unwrap();

    let mut status = ServerData::new("Renamed".into(), "world".into());
    status.protocol_version = 2225;
    status.game_version = "1.26.60".into();
    status.player_count = 2;
    status.max_player_count = 3;
    server.set_status(status);

    let response = get_status(server.http_addr()).await;
    assert!(response.contains("\"name\":\"Renamed\""), "{response}");
    assert!(response.contains("\"players\":2"), "{response}");
    assert!(response.contains("\"maxPlayers\":3"), "{response}");

    server.close().await;
}

#[tokio::test]
async fn generates_a_stable_nonce_and_network_id() {
    let server = Server::bind(test_config("127.0.0.1:0")).await.unwrap();
    assert_eq!(server.nonce().len(), 32);
    assert!(server.nonce().chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(server.active_players(), 0);
    server.close().await;
}

#[tokio::test]
async fn rejects_invalid_configuration() {
    let mut config = test_config("127.0.0.1:0");
    config.max_players = 0;
    assert!(Server::bind(config).await.is_err());

    let mut config = test_config("127.0.0.1:0");
    config.max_batch_bytes = 0;
    assert!(Server::bind(config).await.is_err());
}
