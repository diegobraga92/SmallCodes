//! A consistent-hashing ring. Each node is placed at several *virtual* points on
//! a 64-bit circle; a key maps to the first node clockwise from its hash. Adding
//! or removing a node only remaps the keys that fall in that node's arcs.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn hash(value: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// A ring of nodes, each replicated at `replicas` virtual positions.
#[derive(Default)]
pub struct Ring {
    /// Sorted `(position, node)` pairs.
    vnodes: Vec<(u64, String)>,
}

impl Ring {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a node at `replicas` virtual positions and re-sort the ring.
    pub fn add_node(&mut self, node: &str, replicas: usize) {
        for r in 0..replicas {
            let position = hash(&format!("{node}#{r}"));
            self.vnodes.push((position, node.to_string()));
        }
        self.vnodes.sort();
    }

    /// The node responsible for `key`, or `None` if the ring is empty.
    pub fn get(&self, key: &str) -> Option<&str> {
        if self.vnodes.is_empty() {
            return None;
        }
        let target = hash(key);
        // First vnode at or after the key's position (clockwise), wrapping.
        let index = self
            .vnodes
            .iter()
            .position(|(position, _)| *position >= target)
            .unwrap_or(0);
        Some(self.vnodes[index].1.as_str())
    }

    /// Number of distinct physical nodes.
    pub fn node_count(&self) -> usize {
        let mut names: Vec<&str> = self.vnodes.iter().map(|(_, n)| n.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vnodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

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
        let mut seen = HashSet::new();
        for i in 0..1000 {
            seen.insert(ring.get(&format!("key-{i}")).unwrap().to_string());
        }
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
        assert!(moved > 0);
        assert!(moved < before.len());
    }
}
