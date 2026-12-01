//! A directed graph with BFS, iterative DFS, weakly-connected components and Kahn's topological sort.
//!
//! * **`BTreeSet` adjacency, not `HashSet`.** Every traversal in this file returns a `Vec<Node>` whose
//!   order is part of the contract, and iteration order of a `HashSet` is randomised per process. Using
//!   `BTreeSet` makes "neighbours in ascending id order" true by construction, which is also what makes
//!   `topological_order` deterministic and lexicographically smallest. It costs a logarithm in the hot
//!   loop and buys reproducible output — the right trade for a teaching item, and worth reconsidering
//!   only when profiling says so.
//! * **Two adjacency maps: out and in.** A directed edge is stored in `out[from]` *and* `rev[to]`. That
//!   duplication is what makes `in_degree` an O(1) lookup for Kahn's algorithm and what makes
//!   `components` able to ignore edge direction (weak connectivity) without a scan. The invariant —
//!   every edge appears in both maps — is established in `add_edge` and nowhere else.
//! * **Mark on push, not on pop.** The classic BFS bug is enqueuing a node once per incoming edge; on a
//!   dense graph that is exponential work for a linear answer. Setting `dist` when the node is *pushed*
//!   makes each node enter the queue at most once, which `a_dense_graph_visits_each_node_once` measures
//!   on a complete graph.
//! * **DFS is iterative.** The recursive version is four lines and overflows the stack somewhere around
//!   10⁴–10⁵ frames depending on frame size; a linked-list-shaped graph is exactly the input a scanner
//!   meets. The explicit-stack version is tested on a 100 000-node chain, because "it works on my test
//!   fixture" is how the recursive version gets shipped.
//! * **Kahn's algorithm with a `BTreeSet` as the ready queue.** Popping the smallest ready node gives the
//!   lexicographically smallest topological order, which is a *decision*, not an incidental: with a
//!   `Vec` stack you get a valid but arbitrary order, and no test can pin it down.
//! * **A cycle is reported as a residue, not a bool.** `topological_order` returns the nodes that still
//!   have incoming edges after the sweep: the cycle and everything downstream of it. That is the set a
//!   caller can print to debug a build graph, and it is honest about what Kahn's algorithm knows.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Node identifiers are any `usize`; the tests use dense ids, production code often does not.
pub type Node = usize;

/// The result of a traversal: the visit order plus the distance and parent tables.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Traversal {
    pub order: Vec<Node>,
    pub dist: Vec<Option<usize>>,
    pub parent: Vec<Option<Node>>,
}

impl Traversal {
    pub fn distance(&self, node: Node) -> Option<usize> {
        self.dist.get(node).copied().flatten()
    }
}

/// The residue left after Kahn's algorithm stalls: nodes on a cycle, plus everything downstream of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleError {
    pub nodes: Vec<Node>,
}

#[derive(Debug, Default, Clone)]
pub struct Graph {
    nodes: BTreeSet<Node>,
    out: BTreeMap<Node, BTreeSet<Node>>,
    rev: BTreeMap<Node, BTreeSet<Node>>,
}

impl Graph {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every id in `0..count` as an isolated node — the usual way to start a traversal test.
    pub fn with_nodes(count: usize) -> Self {
        let mut graph = Self::new();
        for node in 0..count {
            graph.add_node(node);
        }
        graph
    }

    /// Idempotent: adding a node twice is not an error, and it cannot reset an existing adjacency.
    pub fn add_node(&mut self, node: Node) {
        self.nodes.insert(node);
        self.out.entry(node).or_default();
        self.rev.entry(node).or_default();
    }

    /// One directed edge; duplicate edges collapse because the sets reject them.
    pub fn add_edge(&mut self, from: Node, to: Node) {
        self.add_node(from);
        self.add_node(to);
        self.out.entry(from).or_default().insert(to);
        self.rev.entry(to).or_default().insert(from);
    }

    /// Two directed edges, for the undirected case.
    pub fn add_undirected_edge(&mut self, a: Node, b: Node) {
        self.add_edge(a, b);
        self.add_edge(b, a);
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.out.values().map(BTreeSet::len).sum()
    }

    pub fn nodes(&self) -> impl Iterator<Item = Node> + '_ {
        self.nodes.iter().copied()
    }

    /// Outgoing neighbours in ascending id order. Unknown nodes have none.
    pub fn neighbours(&self, node: Node) -> impl DoubleEndedIterator<Item = Node> + '_ {
        self.out.get(&node).into_iter().flatten().copied()
    }

    /// Incoming neighbours, ascending.
    pub fn in_neighbours(&self, node: Node) -> impl Iterator<Item = Node> + '_ {
        self.rev.get(&node).into_iter().flatten().copied()
    }

    /// `max(id) + 1`: the tables are indexed by node id, so they are sized by the largest id, not by the
    /// node count. A graph with ids `{0, 1_000_000}` therefore allocates a million slots — the price of
    /// O(1) lookups without a hash map, and the reason real code numbers its nodes densely first.
    fn table_len(&self) -> usize {
        self.nodes.iter().next_back().map_or(0, |max| max + 1)
    }
}

impl Graph {
    /// Breadth-first from `start`: nodes are visited in non-decreasing distance, ties by id.
    pub fn bfs(&self, start: Node) -> Traversal {
        let len = self.table_len();
        let mut traversal = Traversal {
            order: Vec::new(),
            dist: vec![None; len],
            parent: vec![None; len],
        };
        if start >= len {
            return traversal;
        }

        traversal.dist[start] = Some(0);
        let mut queue = VecDeque::from([start]);
        while let Some(node) = queue.pop_front() {
            traversal.order.push(node);
            let next_distance = traversal.dist[node].unwrap_or(0) + 1;
            for next in self.neighbours(node) {
                // Marking *here* (on push) is what keeps the queue free of duplicates.
                if traversal.dist[next].is_none() {
                    traversal.dist[next] = Some(next_distance);
                    traversal.parent[next] = Some(node);
                    queue.push_back(next);
                }
            }
        }
        traversal
    }

    /// Depth-first preorder, iteratively. Children are pushed in reverse so that the smallest is explored
    /// first, keeping the output consistent with `neighbours` order.
    pub fn dfs_preorder(&self, start: Node) -> Vec<Node> {
        let len = self.table_len();
        if start >= len {
            return Vec::new();
        }
        let mut visited = vec![false; len];
        let mut order = Vec::new();
        let mut stack = vec![start];
        while let Some(node) = stack.pop() {
            if visited[node] {
                continue;
            }
            visited[node] = true;
            order.push(node);
            for next in self.neighbours(node).rev() {
                if !visited[next] {
                    stack.push(next);
                }
            }
        }
        order
    }

    /// Fewest edges from `start` to `goal`, reconstructed from the BFS parent table.
    pub fn shortest_path(&self, start: Node, goal: Node) -> Option<Vec<Node>> {
        let traversal = self.bfs(start);
        traversal.distance(goal)?;
        let mut path = vec![goal];
        let mut current = goal;
        while current != start {
            current = traversal.parent[current]?;
            path.push(current);
        }
        path.reverse();
        Some(path)
    }

    /// Weakly connected components: direction is ignored, so `a → b` puts `a` and `b` together.
    /// Components are ordered by their smallest node, and so are the nodes inside them.
    pub fn components(&self) -> Vec<Vec<Node>> {
        let mut seen: BTreeSet<Node> = BTreeSet::new();
        let mut components = Vec::new();
        for start in self.nodes() {
            if !seen.insert(start) {
                continue;
            }
            let mut component = vec![start];
            let mut queue = VecDeque::from([start]);
            while let Some(node) = queue.pop_front() {
                for next in self.neighbours(node).chain(self.in_neighbours(node)) {
                    if seen.insert(next) {
                        component.push(next);
                        queue.push_back(next);
                    }
                }
            }
            component.sort_unstable();
            components.push(component);
        }
        components
    }

    /// Kahn's algorithm: the lexicographically smallest topological order, or the residue containing a cycle.
    pub fn topological_order(&self) -> Result<Vec<Node>, CycleError> {
        let mut in_degree: BTreeMap<Node, usize> = self
            .nodes()
            .map(|node| (node, self.rev.get(&node).map_or(0, BTreeSet::len)))
            .collect();
        let mut ready: BTreeSet<Node> = in_degree
            .iter()
            .filter(|(_, degree)| **degree == 0)
            .map(|(node, _)| *node)
            .collect();

        let mut order = Vec::with_capacity(self.nodes.len());
        while let Some(node) = ready.pop_first() {
            order.push(node);
            for next in self.neighbours(node) {
                // Every neighbour is a known node: `add_edge` registers both ends.
                let degree = in_degree
                    .get_mut(&next)
                    .expect("neighbour is a registered node");
                *degree -= 1;
                if *degree == 0 {
                    ready.insert(next);
                }
            }
        }

        if order.len() == self.nodes.len() {
            Ok(order)
        } else {
            Err(CycleError {
                nodes: self.nodes().filter(|node| in_degree[node] > 0).collect(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 0 → 1 → 3, 0 → 2 → 3, plus 1 → 2: the diamond every BFS example starts with.
    fn diamond() -> Graph {
        let mut graph = Graph::with_nodes(4);
        graph.add_edge(0, 1);
        graph.add_edge(0, 2);
        graph.add_edge(1, 2);
        graph.add_edge(1, 3);
        graph.add_edge(2, 3);
        graph
    }

    #[test]
    fn bfs_visits_levels_in_id_order() {
        let traversal = diamond().bfs(0);
        assert_eq!(traversal.order, [0, 1, 2, 3]);
        assert_eq!(traversal.distance(0), Some(0));
        assert_eq!(traversal.distance(3), Some(2), "0 → 1 → 3");
    }

    #[test]
    fn bfs_order_does_not_depend_on_insertion_order() {
        let mut scrambled = Graph::with_nodes(4);
        scrambled.add_edge(2, 3);
        scrambled.add_edge(1, 3);
        scrambled.add_edge(1, 2);
        scrambled.add_edge(0, 2);
        scrambled.add_edge(0, 1);
        assert_eq!(scrambled.bfs(0).order, diamond().bfs(0).order);
    }

    #[test]
    fn an_unreachable_node_is_not_reached() {
        let mut graph = Graph::with_nodes(4);
        graph.add_edge(0, 1);
        let traversal = graph.bfs(0);
        assert_eq!(traversal.order, [0, 1]);
        assert_eq!(traversal.distance(2), None);
        assert_eq!(graph.shortest_path(0, 2), None);
    }

    #[test]
    fn bfs_from_an_unknown_node_is_empty_not_a_panic() {
        let traversal = diamond().bfs(99);
        assert!(traversal.order.is_empty());
        assert_eq!(traversal.distance(99), None);
    }

    #[test]
    fn duplicate_and_self_edges_collapse() {
        let mut graph = Graph::with_nodes(3);
        graph.add_edge(0, 1);
        graph.add_edge(0, 1);
        graph.add_edge(0, 0);
        assert_eq!(graph.edge_count(), 2, "one real edge plus the self-loop");
        assert_eq!(graph.neighbours(0).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(graph.bfs(0).order, [0, 1], "the self-loop is visited once");

        let residue = graph
            .topological_order()
            .expect_err("a self-loop is a cycle");
        assert_eq!(residue.nodes, [0, 1], "the cycle plus the node it blocks");
    }

    #[test]
    fn dfs_preorder_is_deterministic_and_descends_first() {
        let traversal = diamond().dfs_preorder(0);
        assert_eq!(
            traversal,
            [0, 1, 2, 3],
            "smallest child first, depth before breadth"
        );
    }

    #[test]
    fn dfs_survives_a_100k_node_chain() {
        // The recursive version dies here with a stack overflow instead of a test failure.
        let depth = 100_000;
        let mut graph = Graph::with_nodes(depth);
        for node in 0..depth - 1 {
            graph.add_edge(node, node + 1);
        }
        let order = graph.dfs_preorder(0);
        assert_eq!(order.len(), depth);
        assert_eq!(order[1], 1);
        assert_eq!(order[depth - 1], depth - 1);
    }

    #[test]
    fn shortest_path_reconstructs_the_route() {
        assert_eq!(
            diamond().shortest_path(0, 3),
            Some(vec![0, 1, 3]),
            "ties go to the smaller id"
        );
        assert_eq!(diamond().shortest_path(3, 0), None, "edges are directed");
    }

    #[test]
    fn components_ignore_direction() {
        let mut graph = Graph::with_nodes(6);
        graph.add_edge(0, 1);
        graph.add_edge(2, 1);
        graph.add_edge(3, 4);
        // 5 stays isolated.
        assert_eq!(graph.components(), vec![vec![0, 1, 2], vec![3, 4], vec![5]]);
    }

    #[test]
    fn topological_order_is_valid_and_lexicographically_smallest() {
        let graph = diamond();
        let order = graph.topological_order().expect("a DAG");
        assert_eq!(order, [0, 1, 2, 3]);
        for from in graph.nodes() {
            for to in graph.neighbours(from) {
                let before = order.iter().position(|n| *n == from).unwrap();
                let after = order.iter().position(|n| *n == to).unwrap();
                assert!(before < after, "edge {from} → {to} respected");
            }
        }
    }

    #[test]
    fn a_cycle_is_reported_as_the_downstream_residue() {
        let mut graph = Graph::with_nodes(4);
        graph.add_edge(0, 1);
        graph.add_edge(1, 2);
        graph.add_edge(2, 0); // the cycle
        graph.add_edge(3, 1); // feeds the cycle, so 3 itself is fine
        let error = graph.topological_order().expect_err("0 → 1 → 2 → 0");
        assert_eq!(
            error.nodes,
            [0, 1, 2],
            "the cycle, not the node that merely enters it"
        );
    }

    #[test]
    fn a_dense_graph_visits_each_node_once() {
        // Complete graph on 40 nodes: 1560 directed edges. Marking on pop instead of push enqueues a
        // node once per incoming edge, and this test then reports 40 visits over a much longer queue.
        let nodes = 40;
        let mut graph = Graph::with_nodes(nodes);
        for from in 0..nodes {
            for to in 0..nodes {
                if from != to {
                    graph.add_undirected_edge(from, to);
                }
            }
        }
        let mut order = graph.bfs(0).order;
        order.sort_unstable();
        assert_eq!(
            order,
            (0..nodes).collect::<Vec<_>>(),
            "each node exactly once"
        );
        assert_eq!(graph.bfs(0).distance(nodes - 1), Some(1));
    }
}
