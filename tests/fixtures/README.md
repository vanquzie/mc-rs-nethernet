# Fixtures - real client captures

Nothing here is synthetic. Each file is a byte-exact payload received from a
vanilla client; never edit one to make a test pass.

## `request-network-settings-2225.bin`

- **Origin**: first real NetherNet session, 2026-12-03 16:03:05 UTC.
- **Client**: Minecraft Bedrock **1.26.62.1** on Android, over the LAN.
  The signaling identity is deliberately not published.
- **Server**: `mc-rs-nethernet` under a capture harness on a Windows PC,
  HTTP signaling, LAN discovery also enabled.
- **Transport**: HTTP `GET /v1/join`, `POST /v1/join/{networkID}`, ICE, DTLS 1.2,
  SCTP, reliable data channel. The peer was accepted at 16:02:58, this batch
  arrived at 16:03:05, and the client closed at 16:03:15 because the harness
  echoed the request instead of answering it.

### Layout (7 bytes)

```
06  c1 01  00 00 08 b1
|   |  |   \___________/  protocol version, big-endian i32 = 2225
|   |  \_______________/  packet id, VarInt = 193 = 0xC1 RequestNetworkSettings
|   \__________________/  batch payload (6 bytes)
\______________________/  batch length, VarInt = 6
```

### What it proves

- 1.26.62.1 really speaks the upstream transport, and it negotiated a reliable
  SCTP association with this crate.
- The client's first batch is `RequestNetworkSettings` carrying **2225**, so the
  protocol version matches and the server must answer with `NetworkSettings`.
- Message framing on the wire is the plain Bedrock batch: length VarInt, then
  packets. There is no extra NetherNet framing on the data channel.
