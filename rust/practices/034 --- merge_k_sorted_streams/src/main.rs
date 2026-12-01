//! Demo: four sorted log streams merged by timestamp, with the source of each line shown.

use merge_k_sorted_streams::merge_k;

fn main() {
    let streams: Vec<Vec<(u64, &str)>> = vec![
        vec![(100, "api-1  GET /users"), (400, "api-1  GET /orders")],
        vec![(150, "api-2  POST /users"), (250, "api-2  GET /users")],
        vec![(120, "db-1   BEGIN"), (200, "db-1   COMMIT")],
        vec![(300, "cron   tick")],
    ];

    println!(
        "{} streams, {} lines total",
        streams.len(),
        streams.iter().flatten().count()
    );
    let mut merge = merge_k(
        streams
            .iter()
            .map(|stream| stream.iter().copied())
            .collect(),
    );
    while let Some(((at, line), source)) = merge.next_with_source() {
        println!("t={at:<5} [stream {source}] {line}");
    }

    println!(
        "\nyielded {} items, pulled {} from the sources, {} streams still live: the merge buffers one item \
         per stream, never the whole input",
        merge.produced(),
        merge.pulled(),
        merge.live_streams()
    );
}
