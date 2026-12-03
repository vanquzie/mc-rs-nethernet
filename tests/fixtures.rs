//! Golden test for the captured real-client batches.
//!
//! The fixtures are byte-exact payloads from a vanilla client (see
//! `tests/fixtures/README.md`). This test locks the framing the wrapper hands to
//! MC-RS: one complete batch, `VarInt length` then packets.

fn read_varint(bytes: &[u8], at: &mut usize) -> u32 {
    let mut value = 0u32;
    let mut shift = 0;
    loop {
        let byte = bytes[*at];
        *at += 1;
        value |= u32::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

#[test]
fn request_network_settings_2225_decodes() {
    let batch = include_bytes!("fixtures/request-network-settings-2225.bin");

    let mut at = 0;
    let batch_len = read_varint(batch, &mut at) as usize;
    assert_eq!(batch_len, 6, "batch length");
    assert_eq!(
        batch.len(),
        at + batch_len,
        "declared length matches the file"
    );

    let packet_id = read_varint(batch, &mut at);
    assert_eq!(packet_id, 0xC1, "RequestNetworkSettings");

    let protocol = u32::from_be_bytes(batch[at..at + 4].try_into().unwrap());
    assert_eq!(protocol, 2225, "client requests the 1.26.60 protocol");
    assert_eq!(at + 4, batch.len(), "no trailing bytes");
}
