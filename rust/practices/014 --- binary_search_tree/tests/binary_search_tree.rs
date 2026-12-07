use binary_search_tree::Bst;

#[test]
fn insert_contains_and_dedupe() {
    let mut tree = Bst::new();
    assert!(tree.insert(5));
    assert!(tree.insert(3));
    assert!(tree.insert(8));
    assert!(!tree.insert(5)); // duplicate
    assert_eq!(tree.len(), 3);
    assert!(tree.contains(&3));
    assert!(!tree.contains(&7));
    assert!(!tree.is_empty());
}

#[test]
fn inorder_is_sorted() {
    let mut tree = Bst::new();
    for v in [5, 2, 8, 1, 9, 3, 7] {
        tree.insert(v);
    }
    let sorted: Vec<i32> = tree.inorder().copied().collect();
    assert_eq!(sorted, [1, 2, 3, 5, 7, 8, 9]);
}

#[test]
fn works_with_strings() {
    let mut tree = Bst::new();
    for w in ["pear", "apple", "fig"] {
        tree.insert(w);
    }
    let words: Vec<&str> = tree.inorder().copied().collect();
    assert_eq!(words, ["apple", "fig", "pear"]);
}

#[test]
fn empty_tree_iterates_nothing() {
    let tree: Bst<i32> = Bst::new();
    assert_eq!(tree.inorder().count(), 0);
    assert!(tree.is_empty());
}
