//! LAN discovery: a real `scan()` broadcast must find the advertised server.
//!
//! This exercises the exact path the vanilla client uses on the "LAN" tab:
//! a broadcast request on UDP 7551 answered with `ServerData`. It needs a real
//! network interface (Windows loops broadcast packets back to local listeners),
//! so it binds an unusual port to stay clear of a running server.

use std::net::SocketAddr;
use std::time::Duration;

use mc_rs_nethernet::{Config, Server, ServerData};

#[ignore = "needs broadcast loopback (works on Windows, not in CI containers)"]
#[tokio::test(flavor = "multi_thread")]
async fn scan_finds_the_advertised_server() {
    let discovery = SocketAddr::from(([0, 0, 0, 0], 17551));
    let network_id = 0x1122_3344_5566_7788;

    let mut status = ServerData::new("Lan Probe".into(), "probe-world".into());
    status.protocol_version = 2225;
    status.game_version = "1.26.62.1".into();
    status.flag_a = false;
    status.flag_b = true;

    let server = Server::bind(Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        discovery: Some(discovery),
        network_id: Some(network_id),
        status,
        identity: mc_rs_nethernet::IdentitySource::Generate {
            domain: "test".into(),
        },
        ..Config::default()
    })
    .await
    .expect("bind");

    let found = nethernet_tokio::signaling::lan::scan(0, discovery.port(), Duration::from_secs(3))
        .await
        .expect("scan");

    assert!(
        found.contains_key(&network_id),
        "discovery did not advertise network {network_id:#x}: {found:?}"
    );
    let data = &found[&network_id];
    assert_eq!(data.server_name, "Lan Probe");
    assert_eq!(data.level_name, "probe-world");
    assert_eq!(data.protocol_version, 2225);
    assert_eq!(data.game_version, "1.26.62.1");

    server.close().await;
}
