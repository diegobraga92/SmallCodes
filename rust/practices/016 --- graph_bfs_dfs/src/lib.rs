//! An undirected graph stored as an adjacency list, with breadth-first and
//! depth-first traversals and a reachability check. Neighbours keep insertion
//! order, so traversal order is deterministic.

use std::collections::{HashMap, HashSet, VecDeque};

/// A graph over `usize` node ids.
#[derive(Default)]
pub struct Graph {
    adjacency: HashMap<usize, Vec<usize>>,
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an undirected edge; both endpoints become nodes.
    pub fn add_edge(&mut self, a: usize, b: usize) {
        self.adjacency.entry(a).or_default().push(b);
        self.adjacency.entry(b).or_default().push(a);
    }

    /// Ensure a node exists even with no edges.
    pub fn add_node(&mut self, node: usize) {
        self.adjacency.entry(node).or_default();
    }

    fn neighbours(&self, node: usize) -> &[usize] {
        self.adjacency.get(&node).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Breadth-first order from `start` (level by level).
    pub fn bfs(&self, start: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(start);
        seen.insert(start);
        while let Some(node) = queue.pop_front() {
            order.push(node);
            for &next in self.neighbours(node) {
                if seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        order
    }

    /// Depth-first order from `start` using an explicit stack (pushing
    /// neighbours in reverse so the first neighbour is visited first).
    pub fn dfs(&self, start: usize) -> Vec<usize> {
        let mut order = Vec::new();
        let mut seen = HashSet::new();
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            if !seen.insert(node) {
                continue;
            }
            order.push(node);
            for &next in self.neighbours(node).iter().rev() {
                if !seen.contains(&next) {
                    stack.push(next);
                }
            }
        }
        order
    }

    /// Whether `to` is reachable from `from`.
    pub fn has_path(&self, from: usize, to: usize) -> bool {
        self.bfs(from).contains(&to)
    }

    pub fn node_count(&self) -> usize {
        self.adjacency.len()
    }
}
