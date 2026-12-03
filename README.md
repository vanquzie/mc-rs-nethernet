# mc-rs-nethernet

NetherNet transport wrapper for Minecraft: Bedrock Edition 1.26.60 and later.
It accepts clients over HTTP signaling or LAN discovery and exchanges complete
Bedrock batches. WebRTC, DTLS and SCTP come from
[cinnabar-mc/nethernet](https://github.com/cinnabar-mc/nethernet); packet codecs
and gameplay stay in the consuming server.

## Install

```toml
[dependencies]
mc-rs-nethernet = { git = "https://github.com/vanquzie/mc-rs-nethernet", rev = "<commit>" }
```

Library name `mc_rs_nethernet`, Rust 1.88 or newer. The `rtc` crates are patched
to Cinnabar's fork, as upstream requires; a consuming workspace must repeat that
`[patch.crates-io]` block.

## Usage

```rust,no_run
use mc_rs_nethernet::{Config, Server, ServerData};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let mut status = ServerData::new("My Server".into(), "world".into());
status.protocol_version = 2225;
status.game_version = "1.26.62".into();
status.player_count = 0;
status.flag_a = false; // online (Xbox Live) auth
status.flag_b = true;  // self-signed (offline/LAN) auth

let mut server = Server::bind(Config {
    status,
    ..Config::default()
})
.await?;

while let Some(mut peer) = server.accept().await? {
    tokio::spawn(async move {
        while let Ok(Some(batch)) = peer.recv().await {
            if peer.send(batch).await.is_err() {
                break;
            }
        }
    });
}
# Ok(())
# }
```

`Peer::recv` and `Peer::send` carry one complete Bedrock batch per call, with no
RakNet framing and no application-layer encryption, since DTLS protects the
link. `Server::set_status` re-advertises the status and stamps `session_id`,
`transport_layer` and `connection_type`, which clients treat as transport-owned.

<details>
<summary>Configuration</summary>

| Field | Default | Meaning |
| --- | --- | --- |
| `bind` | `0.0.0.0:19132` | TCP address for HTTP(S) signaling |
| `discovery` | `Some(0.0.0.0:7551)` | UDP address for LAN discovery, `None` to disable |
| `network_id` | `None` | NetherNet network id, random when `None` |
| `status` | empty | Advertisement record served to clients |
| `identity` | `identity.pem` | SDP signing identity, created on first use |
| `tls` | `None` | HTTPS signaling certificate and key |
| `establish_timeout` | 60 s | Budget for transport readiness after an offer |
| `max_players` | 8 | Cross-source accepted-peer cap |
| `max_batch_bytes` | 16 MiB | Largest incoming batch |

</details>

## Platforms

<details>
<summary>Linux and Windows</summary>

```sh
cargo build --release
cargo test
```

> [!NOTE]
> Linux: allow TCP 19132 and UDP 7551 through the host firewall.
> Windows: allow the executable on private networks when Defender Firewall prompts.

</details>

## Tests

`cargo test` covers the HTTP round trip, the status endpoint, the captured
fixture and the doctest. The two LAN tests need broadcast loopback and are
ignored by default:

```sh
cargo test -- --ignored
```

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). Upstream
attribution is in [NOTICE](NOTICE).
