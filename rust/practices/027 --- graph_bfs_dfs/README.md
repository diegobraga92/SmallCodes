# 027 · Graph with BFS and DFS

A directed graph with deterministic traversals: BFS with distances and parents, iterative DFS, weakly-connected
components and Kahn's topological sort that reports its cycle residue. The lesson is not the algorithms — they
are textbook — but the three decisions that make their output reproducible and their edge cases survivable.

## Problem

- `Graph` over `usize` node ids: `add_node`, `add_edge` (directed), `add_undirected_edge`.
- `bfs(start)` → visit order, distance table, parent table; unreachable nodes stay `None`.
- `dfs_preorder(start)` → depth-first order, **iteratively** (a 100k chain must not overflow the stack).
- `shortest_path(start, goal)` → the fewest-edges route, or `None`.
- `components()` → weakly connected components, direction ignored.
- `topological_order()` → `Result<Vec<Node>, CycleError>`; the error carries the nodes that could not be ordered.

## Interface

```rust
pub type Node = usize;

pub struct Traversal { pub order: Vec<Node>, pub dist: Vec<Option<usize>>, pub parent: Vec<Option<Node>> }
impl Traversal { pub fn distance(&self, node: Node) -> Option<usize>; }

pub struct CycleError { pub nodes: Vec<Node> }

impl Graph {
    pub fn new() -> Self;
    pub fn with_nodes(count: usize) -> Self;
    pub fn add_node(&mut self, node: Node);
    pub fn add_edge(&mut self, from: Node, to: Node);
    pub fn add_undirected_edge(&mut self, a: Node, b: Node);
    pub fn neighbours(&self, node: Node) -> impl DoubleEndedIterator<Item = Node> + '_;
    pub fn in_neighbours(&self, node: Node) -> impl Iterator<Item = Node> + '_;
    pub fn bfs(&self, start: Node) -> Traversal;
    pub fn dfs_preorder(&self, start: Node) -> Vec<Node>;
    pub fn shortest_path(&self, start: Node, goal: Node) -> Option<Vec<Node>>;
    pub fn components(&self) -> Vec<Vec<Node>>;
    pub fn topological_order(&self) -> Result<Vec<Node>, CycleError>;
}
```

## Why this design

1. **`BTreeSet` adjacency, not `HashSet`.** Every traversal here returns an order that is part of the contract,
   and `HashSet` iteration order is randomised per process — the same graph would print differently on every
   run, and no test could pin the output. `BTreeSet` makes "neighbours ascending" true by construction. The
   cost is a log factor in the inner loop; a hash map with a pre-sorted neighbour `Vec` is the performance
   answer, and it is a different item.
2. **Two adjacency maps, `out` and `rev`.** Storing every edge in `out[from]` *and* `rev[to]` costs one extra
   `BTreeSet` insert per edge and buys two things: `in_degree` is a lookup rather than a scan (Kahn's
   algorithm), and weak components can walk `out ∪ rev` without inverting the graph. The invariant is
   established in exactly one place, `add_edge`.
3. **Mark on push, not on pop.** In BFS the visited check must happen when a node is *enqueued*. Marking on
   pop lets a node enter the queue once per incoming edge: on a complete graph that is 1560 enqueues for 40
   nodes, and on a denser one the queue is quadratic in space. `a_dense_graph_visits_each_node_once` measures
   exactly that on a 40-node complete graph.
4. **DFS is iterative.** The recursive version is shorter and dies on a linked-list-shaped graph — the shape a
   file scanner or a dependency walker actually meets. The explicit stack pushes children in reverse so the
   smallest is explored first, keeping DFS consistent with `neighbours` order; a 100 000-node chain is in the
   test suite precisely because a stack overflow is not a failing assertion, it is a crashed process.
5. **Kahn's algorithm with a `BTreeSet` ready queue** yields the lexicographically smallest valid order. With a
   `Vec` stack you get a *valid* order that changes when the graph gains an unrelated edge — deterministic
   output is worth the `log n` pop.
6. **A cycle is a residue, not a bool.** After the sweep, the nodes with non-zero in-degree are the cycle *plus
   everything downstream of it*. That is the set a build-graph error message should print, and it is the honest
   answer: Kahn's algorithm cannot tell you which nodes form the cycle, only which ones it could not place.
7. **Tables are indexed by node id, so they are sized `max(id) + 1`.** Sparse ids therefore cost memory (the
   documented downside), and `bfs(99)` on a 4-node graph is an empty traversal rather than a panic. Dense
   numbering first is what real systems do, and this is where a reader sees why.

## Complexity

| operation | time | space |
|---|---|---|
| `add_edge` | O(log d) per touched adjacency set | O(1) |
| `bfs` / `dfs_preorder` | O(V + E log d) — the log is `BTreeSet` iteration | O(max id) tables |
| `shortest_path` | O(V + E log d) + O(path) | same as BFS |
| `components` | O(V + E log d) | O(V) |
| `topological_order` | O((V + E) log V) — the ready set is ordered | O(V) |

`d` is the out-degree of a node. Replacing `BTreeSet` with a sorted `Vec` built once moves the log into
construction; that is the optimisation to reach for when a traversal hot loop shows up in a profile.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `HashSet` adjacency | traversal order changes per process, so tests pass locally and fail in CI | the design: `BTreeSet` |
| Visiting check on pop instead of push | duplicate queue entries, quadratic memory on dense graphs | `a_dense_graph_visits_each_node_once` |
| Recursive DFS | stack overflow on a chain graph — process death, not a failed assertion | `dfs_survives_a_100k_node_chain` |
| Pushing children in forward order | DFS descends into the *largest* child first: reversed from `neighbours` | `dfs_preorder_is_deterministic_and_descends_first` |
| No `rev` map, `in_degree` by scanning | O(V·E) topological sort, and components that split on edge direction | `components_ignore_direction` |
| Returning `bool` for a cycle | the caller cannot say *which* nodes are stuck | `a_cycle_is_reported_as_the_downstream_residue` |
| Storing duplicate edges as duplicates | BFS and in-degree double-count, so a DAG is reported as cyclic | `duplicate_and_self_edges_collapse` |
| Self-loop treated as a normal edge | it is a one-node cycle and must block a topological order | `duplicate_and_self_edges_collapse` |
| Tables indexed by node count, not max id | panic on sparse ids, or a silently truncated traversal | `bfs_from_an_unknown_node_is_empty_not_a_panic` |

## Follow-ups

- **Dijkstra** on the same structure with a `BinaryHeap<Reverse<(u64, Node)>>`: item 026 gives the heap idiom,
  and the discipline of a `Reverse` key transfers directly.
- **Tarjan's SCC** to answer "which nodes are *actually* in the cycle" instead of Kahn's residue — that is the
  upgrade this item deliberately stops short of.
- **CSR (compressed sparse row)** layout: flatten `out` into `offsets + targets` arrays for cache-friendly
  traversal, then re-run the dense-graph test and compare. The API can stay identical.

## Drills

[`X01`](../../README.md#x01--borrow-checker-archaeology) (four ways to own a graph,
and the signature failure of each) in [§5](../../README.md#5-theory-drills).
The exercise local to this item is still worth doing: delete `rev`, reimplement
`topological_order` and `components` without it, and write down which complexity
class you lost. Then swap `BTreeSet` for `HashSet` and watch which tests become
nondeterministic — that is the bug this item exists to prevent.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row, and the C++ counterpart of
this number is a different artefact entirely. Written for this item: the `out`/`rev` pair, the residue-style
`CycleError`, the `BTreeSet` ready queue, the max-id-sized tables, and the twelve tests including the 100k-chain
DFS and the dense-graph enqueue check.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
