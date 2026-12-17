//! Prototype wire wrapper: length, payload, CRC32C. A prototype decode either
//! returns the exact payload or fails, so "decoded correctly" is unambiguous.

pub fn wrap(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 6);
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(payload);
    let crc = nayr_wire::crc32c(payload);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

pub fn unwrap(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 6 {
        return None;
    }
    let len = u16::from_be_bytes([bytes[0], bytes[1]]) as usize;
    if len + 6 > bytes.len() {
        return None;
    }
    let payload = &bytes[2..2 + len];
    let crc = u32::from_be_bytes([bytes[2 + len], bytes[3 + len], bytes[4 + len], bytes[5 + len]]);
    if nayr_wire::crc32c(payload) != crc {
        return None;
    }
    Some(payload.to_vec())
}
