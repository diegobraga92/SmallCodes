use deduplicator::{BloomFilter, Deduplicator};

#[test]
fn filter_has_no_false_negatives() {
    let mut filter = BloomFilter::new(1024, 4);
    let keys = ["alpha", "beta", "gamma", "delta"];
    for key in keys {
        filter.insert(key);
    }
    for key in keys {
        assert!(filter.might_contain(key), "missing {key}");
    }
}

#[test]
fn empty_filter_contains_nothing_of_this_key() {
    let filter = BloomFilter::new(4096, 4);
    assert!(!filter.might_contain("unseen"));
}

#[test]
fn deduplicator_reports_first_seen_once() {
    let mut dedup = Deduplicator::for_capacity(100);
    assert!(dedup.first_seen("id-1"));
    assert!(!dedup.first_seen("id-1"));
    assert!(dedup.first_seen("id-2"));
    assert!(!dedup.first_seen("id-2"));
    assert!(!dedup.first_seen("id-1"));
}

#[test]
fn high_capacity_keeps_false_positives_low() {
    let mut dedup = Deduplicator::for_capacity(10_000);
    let mut unique = 0;
    for i in 0..1_000 {
        if dedup.first_seen(&format!("key-{i}")) {
            unique += 1;
        }
    }
    // With 10 bits/element the false-positive rate is tiny; allow slack.
    assert!(unique >= 985, "unique was {unique}");
}
