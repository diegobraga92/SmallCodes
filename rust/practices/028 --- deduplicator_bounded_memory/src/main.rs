//! Demo: a crawl-style stream with a bounded deduplicator, showing what it suppresses and what it forgets.

use deduplicator_bounded_memory::{BoundedDeduplicator, Verdict};

fn main() {
    let mut filter = BoundedDeduplicator::new(4);
    let stream = [
        "a", "b", "c", "a", "d", "b", "e", "f", "g", "h", "i", "a", "b", "j", "a",
    ];

    println!("capacity 4: a key is remembered for one to two generations\n");
    for key in stream {
        let verdict = filter.observe(key);
        let marker = match verdict {
            Verdict::New => "emit ",
            Verdict::Duplicate => "drop ",
        };
        println!(
            "{marker} {key}   (held {}, rotations {})",
            filter.held(),
            filter.stats().rotations
        );
    }

    let stats = filter.stats();
    println!(
        "\n{} new, {} duplicates, {} rotations, peak held {} (bound {})",
        stats.new,
        stats.duplicates,
        stats.rotations,
        stats.peak_held,
        2 * filter.capacity()
    );
}
