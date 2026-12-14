//! A generic binary search tree with an in-order iterator that yields borrowed
//! values in sorted order — built on an explicit stack, no recursion in the hot
//! path.

struct Node<T> {
    value: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

/// A binary search tree over any `Ord` type.
pub struct Bst<T> {
    root: Option<Box<Node<T>>>,
    len: usize,
}

impl<T> Default for Bst<T> {
    fn default() -> Self {
        Bst {
            root: None,
            len: 0,
        }
    }
}

impl<T: Ord> Bst<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a value; duplicates are ignored. Returns `true` if it was new.
    pub fn insert(&mut self, value: T) -> bool {
        let inserted = insert_into(&mut self.root, value);
        if inserted {
            self.len += 1;
        }
        inserted
    }

    pub fn contains(&self, value: &T) -> bool {
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            current = match value.cmp(&node.value) {
                std::cmp::Ordering::Equal => return true,
                std::cmp::Ordering::Less => node.left.as_deref(),
                std::cmp::Ordering::Greater => node.right.as_deref(),
            };
        }
        false
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// In-order traversal, yielding `&T` in ascending order.
    pub fn inorder(&self) -> InOrder<'_, T> {
        let mut stack = Vec::new();
        push_left(self.root.as_deref(), &mut stack);
        InOrder { stack }
    }
}

fn insert_into<T: Ord>(slot: &mut Option<Box<Node<T>>>, value: T) -> bool {
    match slot {
        None => {
            *slot = Some(Box::new(Node {
                value,
                left: None,
                right: None,
            }));
            true
        }
        Some(node) => match value.cmp(&node.value) {
            std::cmp::Ordering::Less => insert_into(&mut node.left, value),
            std::cmp::Ordering::Greater => insert_into(&mut node.right, value),
            std::cmp::Ordering::Equal => false,
        },
    }
}

fn push_left<'a, T>(mut current: Option<&'a Node<T>>, stack: &mut Vec<&'a Node<T>>) {
    while let Some(node) = current {
        stack.push(node);
        current = node.left.as_deref();
    }
}

/// Borrowing in-order iterator produced by [`Bst::inorder`].
pub struct InOrder<'a, T> {
    stack: Vec<&'a Node<T>>,
}

impl<'a, T> Iterator for InOrder<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        let node = self.stack.pop()?;
        push_left(node.right.as_deref(), &mut self.stack);
        Some(&node.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_contains_and_dedupe() {
        let mut tree = Bst::new();
        assert!(tree.insert(5));
        assert!(tree.insert(3));
        assert!(tree.insert(8));
        assert!(!tree.insert(5));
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
}
