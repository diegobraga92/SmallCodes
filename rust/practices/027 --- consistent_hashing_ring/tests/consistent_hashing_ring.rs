use consistent_hashing_ring::Ring;

#[test]
fn empty_ring_has_no_owner() {
    let ring = Ring::new();
    assert!(ring.is_empty());
    assert_eq!(ring.get("anything"), None);
}

#[test]
fn placement_is_stable() {
    let mut ring = Ring::new();
    ring.add_node("a", 100);
    ring.add_node("b", 100);
    ring.add_node("c", 100);
    assert_eq!(ring.node_count(), 3);
    // Same key always maps to the same node.
    let first = ring.get("user-42").unwrap().to_string();
    for _ in 0..50 {
        assert_eq!(ring.get("user-42").unwrap(), first);
    }
}

#[test]
fn keys_spread_across_nodes() {
    let mut ring = Ring::new();
    for node in ["a", "b", "c"] {
        ring.add_node(node, 150);
    }
    let mut seen = std::collections::HashSet::new();
    for i in 0..1000 {
        seen.insert(ring.get(&format!("key-{i}")).unwrap().to_string());
    }
    // With enough vnodes and keys, every node should own something.
    assert_eq!(seen.len(), 3);
}

#[test]
fn adding_a_node_remaps_only_some_keys() {
    let mut ring = Ring::new();
    ring.add_node("a", 100);
    ring.add_node("b", 100);
    let before: Vec<String> = (0..500)
        .map(|i| ring.get(&format!("k{i}")).unwrap().to_string())
        .collect();
    ring.add_node("c", 100);
    let after: Vec<String> = (0..500)
        .map(|i| ring.get(&format!("k{i}")).unwrap().to_string())
        .collect();
    let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    // Some keys move to the new node, but not all of them.
    assert!(moved > 0);
    assert!(moved < before.len());
}
