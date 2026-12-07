use backup_manifest_diff::{diff, Entry};

#[test]
fn detects_all_change_kinds() {
    let old = vec![
        Entry::new("kept.txt", 1),
        Entry::new("changed.txt", 2),
        Entry::new("gone.txt", 3),
    ];
    let new = vec![
        Entry::new("kept.txt", 1),
        Entry::new("changed.txt", 99),
        Entry::new("brand_new.txt", 4),
    ];
    let d = diff(&old, &new);
    assert_eq!(d.added, ["brand_new.txt"]);
    assert_eq!(d.removed, ["gone.txt"]);
    assert_eq!(d.modified, ["changed.txt"]);
    assert!(!d.is_empty());
}

#[test]
fn identical_manifests_produce_empty_diff() {
    let manifest = vec![Entry::new("a", 1), Entry::new("b", 2)];
    assert!(diff(&manifest, &manifest).is_empty());
}

#[test]
fn ordering_is_independent_of_input_order() {
    let old = vec![Entry::new("z", 1), Entry::new("a", 2)];
    let new = vec![Entry::new("a", 5), Entry::new("z", 6)];
    let d = diff(&old, &new);
    assert_eq!(d.modified, ["a", "z"]);
    assert!(d.added.is_empty());
    assert!(d.removed.is_empty());
}
