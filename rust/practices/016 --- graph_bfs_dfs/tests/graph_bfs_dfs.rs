use graph_bfs_dfs::Graph;

fn sample() -> Graph {
    // 0 - 1 - 3
    // |   |
    // 2   4
    let mut g = Graph::new();
    g.add_edge(0, 1);
    g.add_edge(0, 2);
    g.add_edge(1, 3);
    g.add_edge(1, 4);
    g
}

#[test]
fn bfs_visits_level_by_level() {
    let g = sample();
    assert_eq!(g.bfs(0), [0, 1, 2, 3, 4]);
}

#[test]
fn dfs_visits_depth_first() {
    let g = sample();
    assert_eq!(g.dfs(0), [0, 1, 3, 4, 2]);
}

#[test]
fn reachability() {
    let g = sample();
    assert!(g.has_path(0, 3));
    assert!(g.has_path(2, 4));
    assert!(!g.has_path(2, 99));
}

#[test]
fn isolated_node_counts() {
    let mut g = Graph::new();
    g.add_node(7);
    assert_eq!(g.node_count(), 1);
    assert_eq!(g.bfs(7), [7]);
    assert!(!g.has_path(7, 8));
}
