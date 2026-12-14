//! A compact Type-Length-Value wire format: one type byte, a big-endian `u16`
//! length, then that many value bytes. Decoding is strict — a truncated or
//! oversized record is an error, never a silent partial read.

/// Encode `(type, value)` fields into a TLV byte string.
pub fn encode(fields: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (tag, value) in fields {
        assert!(value.len() <= u16::MAX as usize, "value too large for TLV");
        out.push(*tag);
        out.extend_from_slice(&(value.len() as u16).to_be_bytes());
        out.extend_from_slice(value);
    }
    out
}

/// Decode a TLV byte string into `(type, value)` fields.
pub fn decode(bytes: &[u8]) -> Result<Vec<(u8, Vec<u8>)>, String> {
    let mut fields = Vec::new();
    let mut cursor = 0;
    while cursor < bytes.len() {
        if cursor + 3 > bytes.len() {
            return Err(format!("truncated header at offset {cursor}"));
        }
        let tag = bytes[cursor];
        let len = u16::from_be_bytes([bytes[cursor + 1], bytes[cursor + 2]]) as usize;
        let start = cursor + 3;
        let end = start + len;
        if end > bytes.len() {
            return Err(format!("value overruns buffer (need {len} bytes at {start})"));
        }
        fields.push((tag, bytes[start..end].to_vec()));
        cursor = end;
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let fields: &[(u8, &[u8])] = &[(0x01, b"hello"), (0x02, b"world"), (0x03, b"")];
        let bytes = encode(fields);
        let decoded = decode(&bytes).unwrap();
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0], (0x01, b"hello".to_vec()));
        assert_eq!(decoded[1], (0x02, b"world".to_vec()));
        assert_eq!(decoded[2], (0x03, Vec::new()));
    }

    #[test]
    fn empty_encodes_to_empty() {
        assert_eq!(encode(&[]), Vec::<u8>::new());
        assert_eq!(decode(&[]).unwrap(), Vec::new());
    }

    #[test]
    fn detects_truncation() {
        let bytes = encode(&[(0x01, b"abcdef")]);
        assert!(decode(&bytes[..bytes.len() - 2]).is_err());
        assert!(decode(&bytes[..2]).is_err());
    }

    #[test]
    fn layout_is_type_length_value() {
        let bytes = encode(&[(7, b"hi")]);
        assert_eq!(bytes, vec![7, 0, 2, b'h', b'i']);
    }
}
