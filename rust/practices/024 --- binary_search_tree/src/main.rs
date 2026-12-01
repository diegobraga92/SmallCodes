//! A generic binary search tree: insert, contains, in-order traversal, height.
//!
//! Two things are worth defending. The descent is **iterative** over
//! `&mut Option<Box<Node<T>>>`, because the recursive version is shorter and blows
//! the stack on a degenerate tree -- which sorted input produces. And `height()`
//! exists to make that degeneracy visible: inserting `1..=n` in order gives a
//! linked list of height `n`, not a tree of height `log n`.

use std::cmp::Ordering;

/// One node: a value and two optional subtrees.
struct Node<T: Ord> {
    value: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

/// A binary search tree holding one copy of each value.
pub struct BinSearchTree<T: Ord> {
    root: Option<Box<Node<T>>>,
    /// Tracked rather than computed, so `len()` is O(1). It counts distinct values,
    /// because duplicates are ignored on insert.
    len: usize,
}

impl<T: Ord> BinSearchTree<T> {
    /// An empty tree.
    pub fn new() -> Self {
        Self {
            root: None,
            len: 0,
        }
    }

    /// Number of distinct values stored.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when the tree holds nothing.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Inserts `value`. A duplicate is ignored and `len` does not change.
    ///
    /// Ignoring duplicates rather than counting them is a decision: a multiset
    /// needs a count per node, and every `contains`/`remove` then has to define
    /// "remove one" versus "remove all".
    pub fn insert(&mut self, value: T) {
        // why: iterative descent over `&mut Option<Box<Node<T>>>`. Each step takes
        // a mutable borrow of the *slot* where the next node belongs, so the loop
        // ends holding exactly the `None` to fill -- no parent pointers, no second
        // traversal, and no recursion depth to worry about.
        let mut cursor = &mut self.root;

        while let Some(node) = cursor {
            match value.cmp(&node.value) {
                Ordering::Less => cursor = &mut node.left,
                Ordering::Greater => cursor = &mut node.right,
                Ordering::Equal => return,
            }
        }

        *cursor = Some(Box::new(Node {
            value,
            left: None,
            right: None,
        }));
        self.len += 1;
    }

    /// Whether `value` is stored. O(height), so O(log n) only while balanced.
    pub fn contains(&self, value: &T) -> bool {
        let mut cursor = self.root.as_deref();

        while let Some(node) = cursor {
            match value.cmp(&node.value) {
                Ordering::Less => cursor = node.left.as_deref(),
                Ordering::Greater => cursor = node.right.as_deref(),
                Ordering::Equal => return true,
            }
        }

        false
    }

    /// Values in ascending order.
    ///
    /// In-order traversal is the definition of "sorted" for a BST, which makes it
    /// the cheapest proof that the tree is still a search tree.
    pub fn inorder(&self) -> Vec<&T> {
        fn walk<'a, T: Ord>(node: &'a Option<Box<Node<T>>>, out: &mut Vec<&'a T>) {
            if let Some(node) = node {
                walk(&node.left, out);
                out.push(&node.value);
                walk(&node.right, out);
            }
        }

        let mut values = Vec::with_capacity(self.len);
        walk(&self.root, &mut values);
        values
    }

    /// Height in nodes: 0 for an empty tree, 1 for a single node.
    ///
    /// why: recursive, unlike `insert`. Height is bounded by the *current* depth,
    /// and measuring that depth is the point -- a degenerate tree can make it `n`,
    /// and if this ever overflows the stack the tree was already unusable.
    pub fn height(&self) -> usize {
        fn depth<T: Ord>(node: &Option<Box<Node<T>>>) -> usize {
            match node {
                None => 0,
                Some(node) => 1 + depth(&node.left).max(depth(&node.right)),
            }
        }
        depth(&self.root)
    }
}

// why: a manual `Default`. `#[derive(Default)]` would add a `T: Default` bound, so
// `BinSearchTree<&str>` would stop compiling for a reason that has nothing to do
// with trees.
impl<T: Ord> Default for BinSearchTree<T> {
    fn default() -> Self {
        Self::new()
    }
}

fn main() {
    let mut tree = BinSearchTree::new();
    for value in [5, 3, 7, 1, 3, 9] {
        tree.insert(value);
    }

    println!("len = {}, height = {}", tree.len(), tree.height());
    println!("inorder = {:?}", tree.inorder());
    println!(
        "contains 9 = {}, contains 4 = {}",
        tree.contains(&9),
        tree.contains(&4)
    );
}

#[cfg(test)]
mod tests {
    use super::BinSearchTree;

    #[test]
    fn a_new_tree_is_empty() {
        let tree: BinSearchTree<i32> = BinSearchTree::new();
        assert!(tree.is_empty());
        assert_eq!(tree.len(), 0);
        assert_eq!(tree.height(), 0);
        assert!(tree.inorder().is_empty());
        assert!(!tree.contains(&1));
    }

    #[test]
    fn inorder_traversal_is_sorted_and_deduplicated() {
        let mut tree = BinSearchTree::new();
        for value in [5, 3, 7, 1, 3, 9] {
            tree.insert(value);
        }

        let values: Vec<i32> = tree.inorder().into_iter().copied().collect();
        assert_eq!(values, vec![1, 3, 5, 7, 9]);
        assert_eq!(tree.len(), 5, "the duplicate 3 must not add a node");
    }

    #[test]
    fn contains_finds_present_and_rejects_absent_values() {
        let mut tree = BinSearchTree::new();
        for value in [5, 3, 7, 1] {
            tree.insert(value);
        }

        for present in [5, 3, 7, 1] {
            assert!(tree.contains(&present), "{present} should be present");
        }
        for absent in [0, 2, 4, 6, 8, 9] {
            assert!(!tree.contains(&absent), "{absent} should be absent");
        }
    }

    #[test]
    fn height_matches_shape() {
        // Balanced: 5 at the root, 3 and 7 below it -> two levels.
        let mut balanced = BinSearchTree::new();
        for value in [5, 3, 7] {
            balanced.insert(value);
        }
        assert_eq!(balanced.height(), 2);

        // Sorted insertion: every value goes right, so it is a linked list.
        let mut degenerate = BinSearchTree::new();
        for value in 1..=5 {
            degenerate.insert(value);
        }
        assert_eq!(degenerate.len(), 5);
        assert_eq!(degenerate.height(), 5, "sorted input degenerates the tree");
    }

    #[test]
    fn insertion_order_does_not_change_the_contents() {
        let mut ascending = BinSearchTree::new();
        let mut descending = BinSearchTree::new();
        for value in [1, 2, 3, 4, 5] {
            ascending.insert(value);
        }
        for value in [5, 4, 3, 2, 1] {
            descending.insert(value);
        }

        let a: Vec<i32> = ascending.inorder().into_iter().copied().collect();
        let d: Vec<i32> = descending.inorder().into_iter().copied().collect();
        assert_eq!(a, d);
        assert_eq!(a, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn works_for_any_ord_type() {
        let mut words = BinSearchTree::new();
        for word in ["pear", "apple", "fig"] {
            words.insert(word);
        }
        assert_eq!(words.inorder(), vec![&"apple", &"fig", &"pear"]);
    }
}
