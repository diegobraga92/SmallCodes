//! Demo: a search box where keystrokes are debounced into one query, with and without `max_wait`.

use debouncer::Debouncer;

fn main() {
    let keystrokes: [u64; 8] = [0, 40, 90, 95, 100, 300, 340, 900];

    let mut plain = Debouncer::new(50);
    println!("window 50 ms, no max_wait:");
    for at in keystrokes {
        plain.notify(at);
        if let Some(batch) = plain.tick(at) {
            println!(
                "  t={at:>3} fired: {} call(s) over {} ms",
                batch.calls,
                batch.span()
            );
        }
    }
    if let Some(batch) = plain.tick(1_000) {
        println!(
            "  t=1000 fired: {} call(s) over {} ms",
            batch.calls,
            batch.span()
        );
    }

    // The same stream with a 200 ms ceiling: a sustained typist still gets a query.
    let mut bounded = Debouncer::with_max_wait(50, 200);
    println!("\nwindow 50 ms, max_wait 200 ms:");
    for at in 0..1_000u64 {
        bounded.notify(at);
        if let Some(batch) = bounded.tick(at) {
            println!(
                "  t={at:>3} fired: {} call(s) over {} ms",
                batch.calls,
                batch.span()
            );
        }
    }
    println!("\nleft pending: {}", bounded.pending());
}
