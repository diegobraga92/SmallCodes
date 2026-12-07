use tlv_binary_protocol::{decode, encode};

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
    // Chop off part of the value.
    assert!(decode(&bytes[..bytes.len() - 2]).is_err());
    // Chop into the header itself.
    assert!(decode(&bytes[..2]).is_err());
}

#[test]
fn layout_is_type_length_value() {
    let bytes = encode(&[(7, b"hi")]);
    assert_eq!(bytes, vec![7, 0, 2, b'h', b'i']);
}
