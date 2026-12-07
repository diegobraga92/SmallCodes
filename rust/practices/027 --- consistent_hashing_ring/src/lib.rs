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
