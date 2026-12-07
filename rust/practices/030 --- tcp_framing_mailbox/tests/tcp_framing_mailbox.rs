use tcp_framing_mailbox::{frame, unframe, unframe_all, Mailbox};

#[test]
fn frame_round_trips() {
    let bytes = frame(b"hello");
    assert_eq!(&bytes[..4], &[0, 0, 0, 5]);
    let (payload, consumed) = unframe(&bytes).unwrap();
    assert_eq!(payload, b"hello");
    assert_eq!(consumed, bytes.len());
}

#[test]
fn partial_frame_waits_for_more() {
    let bytes = frame(b"abcdef");
    assert_eq!(unframe(&bytes[..4]), None); // header only
    assert_eq!(unframe(&bytes[..7]), None); // mid-payload
    assert!(unframe(&bytes).is_some());
}

#[test]
fn decodes_multiple_frames_and_ignores_trailing_partial() {
    let mut buffer = frame(b"one");
    buffer.extend(frame(b"two"));
    buffer.extend_from_slice(&frame(b"three")[..5]); // partial
    assert_eq!(
        unframe_all(&buffer),
        vec![b"one".to_vec(), b"two".to_vec()]
    );
}

#[test]
fn mailbox_is_fifo() {
    let mut mailbox = Mailbox::new();
    mailbox.deliver(b"a".to_vec());
    mailbox.deliver(b"b".to_vec());
    assert_eq!(mailbox.len(), 2);
    assert_eq!(mailbox.next(), Some(b"a".to_vec()));
    assert_eq!(mailbox.next(), Some(b"b".to_vec()));
    assert!(mailbox.is_empty());
    assert_eq!(mailbox.next(), None);
}
