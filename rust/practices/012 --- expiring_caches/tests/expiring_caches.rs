use expiring_caches::TtlCache;

#[test]
fn entries_expire_on_schedule() {
    let mut cache = TtlCache::new();
    cache.insert("session", 42, Some(10), 100);
    assert_eq!(cache.get(&"session", 100), Some(&42));
    assert_eq!(cache.get(&"session", 109), Some(&42));
    assert_eq!(cache.get(&"session", 110), None); // at expiry tick it is gone
}

#[test]
fn none_ttl_never_expires() {
    let mut cache = TtlCache::new();
    cache.insert("perm", "v", None, 0);
    assert_eq!(cache.get(&"perm", u64::MAX), Some(&"v"));
}

#[test]
fn purge_removes_only_expired() {
    let mut cache = TtlCache::new();
    cache.insert(1, "a", Some(5), 0); // expires at 5
    cache.insert(2, "b", None, 0); // survives
    cache.insert(3, "c", Some(100), 0);
    assert_eq!(cache.len(), 3);
    assert_eq!(cache.purge(6), 1); // only key 1
    assert_eq!(cache.len(), 2);
    assert_eq!(cache.get(&1, 6), None);
    assert_eq!(cache.get(&2, 6), Some(&"b"));
    assert_eq!(cache.get(&3, 6), Some(&"c"));
}
