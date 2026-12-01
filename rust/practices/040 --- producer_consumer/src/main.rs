//! Demo: a batch of jobs fanned out to several consumers, with timing and failure shown.

use std::time::Instant;

use producer_consumer::{map_many_fallible, map_many_reporting};

fn main() {
    let jobs: Vec<u64> = (1..=8).collect();

    // A job that does actual work, so the parallel run is measurably faster than the serial one.
    let burn = |job: u64| {
        let mut acc = job;
        for _ in 0..2_000_000 {
            acc = acc.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        }
        acc % 1000
    };

    for workers in [1, 4] {
        let started = Instant::now();
        let report = map_many_reporting(jobs.clone(), workers, burn);
        println!(
            "{workers} worker(s): {:>5} ms for {} jobs -> {:?}",
            started.elapsed().as_millis(),
            report.stats.jobs,
            report.results
        );
    }

    println!("\nfailures are values, not panics:");
    let results = map_many_fallible(jobs, 4, |job| {
        if job % 2 == 0 {
            Err(format!("job {job} is even"))
        } else {
            Ok(job * job)
        }
    });
    let failures: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    println!(
        "  ok: {:?}",
        results
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .collect::<Vec<_>>()
    );
    println!("  failed: {failures:?}");
}
