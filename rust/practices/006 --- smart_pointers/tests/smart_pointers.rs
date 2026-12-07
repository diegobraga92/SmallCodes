use smart_pointers::*;

#[test]
fn tree_links_via_weak_parent() {
    let root = Node::new(1);
    let child = Node::new(2);
    Node::add_child(&root, child.clone());
    assert_eq!(root.child_count(), 1);
    assert_eq!(child.parent_value(), Some(1));
}

#[test]
fn dropping_root_frees_children() {
    let root = Node::new(10);
    let child = Node::new(20);
    Node::add_child(&root, child.clone());
    // `child` is held both by the tree and by our local handle.
    assert_eq!(std::rc::Rc::strong_count(&child), 2);
    drop(root);
    // Root gone: the child's weak parent no longer upgrades.
    assert_eq!(child.parent_value(), None);
    assert_eq!(std::rc::Rc::strong_count(&child), 1);
}

#[test]
fn arc_mutex_counter_is_race_free() {
    let counter = SharedCounter::new();
    counter.hammer(8, 1_000);
    assert_eq!(counter.value(), 8_000);
}

#[test]
fn cloned_handles_share_one_counter() {
    let a = SharedCounter::new();
    let b = a.clone();
    a.increment(5);
    b.increment(7);
    assert_eq!(a.value(), 12);
    assert_eq!(b.value(), 12);
}
