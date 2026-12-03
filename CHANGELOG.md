# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-04

### Added

- `Server::bind` with a single `accept` queue fed by HTTP signaling and,
  optionally, LAN discovery on UDP 7551.
- `Peer::recv` / `Peer::send` carrying one complete Bedrock batch per call, with
  no RakNet framing and no application-layer encryption.
- Cross-source player cap (`Config::max_players`) and per-batch size limit
  (`Config::max_batch_bytes`).
- `Server::set_status` re-advertising `ServerData` to every discovery source,
  with transport-owned fields (`session_id`, `transport_layer`,
  `connection_type`) stamped by the wrapper.
- Persistent P-384 identity from a PEM file, or an ephemeral one for tests.
- Golden test for a real vanilla 1.26.62.1 `RequestNetworkSettings` batch.

### Known limitations

- LAN discovery and LAN handshake tests require broadcast loopback; they are
  `#[ignore]`d and run explicitly.
- No HTTPS signaling test: TLS paths are validated but not exercised in CI.
