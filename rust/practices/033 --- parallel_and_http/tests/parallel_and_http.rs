use parallel_and_http::{fetch_length, parallel_map, parallel_sum, Message, MockClient};

#[test]
fn parallel_map_preserves_order() {
    let data: Vec<u64> = (0..1000).collect();
    let out = parallel_map(&data, 4, |&x| x * x);
    assert_eq!(out.len(), 1000);
    assert_eq!(out[10], 100);
    assert_eq!(out[999], 999 * 999);
}

#[test]
fn parallel_sum_matches_serial() {
    let data: Vec<i64> = (1..=1000).collect();
    assert_eq!(parallel_sum(&data, 8), data.iter().sum());
    assert_eq!(parallel_sum(&[], 4), 0);
}

#[test]
fn message_round_trips_and_rejects_junk() {
    let message = Message::new(2, "hello;world");
    assert_eq!(message.encode(), "v2;hello;world");
    assert_eq!(Message::decode("v2;hello;world").unwrap(), message);
    assert!(Message::decode("no-separator").is_err());
    assert!(Message::decode("x1;body").is_err());
    assert!(Message::decode("vX;body").is_err());
}

#[test]
fn mock_client_drives_logic_without_a_network() {
    let mut client = MockClient::new();
    client.stub("https://example.test/", "hello");
    assert_eq!(fetch_length(&client, "https://example.test/"), Ok(5));
    assert_eq!(
        fetch_length(&client, "https://example.test/missing"),
        Err("404 https://example.test/missing".to_string())
    );
}
