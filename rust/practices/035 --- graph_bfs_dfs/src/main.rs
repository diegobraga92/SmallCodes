//! Demo: the same graph walked breadth-first, depth-first, and topologically, then a cycle.

use graph_bfs_dfs::Graph;

fn main() {
    let mut graph = Graph::with_nodes(6);
    for (from, to) in [(0, 1), (0, 2), (1, 3), (2, 3), (3, 4), (1, 4)] {
        graph.add_edge(from, to);
    }
    graph.add_node(5);

    println!(
        "nodes: {}  edges: {}",
        graph.node_count(),
        graph.edge_count()
    );

    let bfs = graph.bfs(0);
    println!("\nBFS from 0: {:?}", bfs.order);
    for node in graph.nodes() {
        println!("  node {node}: distance {:?}", bfs.distance(node));
    }

    println!("\nDFS preorder from 0: {:?}", graph.dfs_preorder(0));
    println!("path 0 → 4: {:?}", graph.shortest_path(0, 4));
    println!("components: {:?}", graph.components());
    println!("topological order: {:?}", graph.topological_order());

    // Now make it cyclic and ask again: the error names the nodes it could not order.
    graph.add_edge(4, 1);
    match graph.topological_order() {
        Ok(order) => println!("\nsurprisingly acyclic: {order:?}"),
        Err(cycle) => println!("\ncycle detected, unresolvable nodes: {:?}", cycle.nodes),
    }
}
