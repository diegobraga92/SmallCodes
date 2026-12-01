//! A bounded-concurrency async worker pool over `JoinSet`.
//!
//! Three pieces, and each one is a question:
//!
//! * [`tokio::task::spawn_blocking`] — `std::fs` blocks. Running it on a reactor
//!   thread would stall every other task scheduled there, so file I/O goes to the
//!   blocking pool even inside async code.
//! * [`JoinSet`] — owns the tasks, so "wait for all of them" and "collect their
//!   results" is one loop, and a task that panics comes back as a `JoinError`
//!   instead of killing the process.
//! * [`Semaphore`] — the actual concurrency limit. `JoinSet` alone will happily run
//!   ten thousand tasks at once.
//!
//! The results are `(path, result)` pairs **in completion order**: the tasks finish
//! when they finish, so the only thing that identifies a result is the path it
//! carries. The original returned bare `Result<usize, String>`, which meant a
//! failure could not be attributed to a file.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

/// Counts the lines in one file.
///
/// The error string carries the path, so a caller never has to guess which input a
/// failure belongs to.
pub async fn process_file(path: &str) -> Result<usize, String> {
    let owned = path.to_owned();
    // why: `spawn_blocking` rather than `tokio::fs`. Either works, but this makes
    // the boundary explicit: blocking work is moved off the reactor thread, and the
    // `JoinError` (a panicked blocking task) is surfaced instead of being lost.
    let contents = tokio::task::spawn_blocking(move || std::fs::read_to_string(owned))
        .await
        .map_err(|join_error| format!("{path}: blocking task failed: {join_error}"))?
        .map_err(|io_error| format!("{path}: {io_error}"))?;

    // why: counting lines is pure CPU on a `String` that is already in memory, so it
    // stays on the async thread. `spawn_blocking` here would add a thread hop and a
    // 1 ms scheduler round trip for nothing -- the original did exactly that.
    Ok(contents.lines().count())
}

/// Processes every path, running at most `max_concurrency` at a time.
///
/// A permit is acquired *before* the task is spawned, which gives backpressure: the
/// caller blocks instead of queueing an unbounded number of futures. The trade is
/// that `process_all_files` is not a pure "submit and return" -- it slows down when
/// the pool is saturated, which is the behaviour a bounded queue would give you.
///
/// # Panics
///
/// Panics when `max_concurrency == 0`, which would deadlock on the first permit.
pub async fn process_all_files(
    paths: Vec<String>,
    max_concurrency: usize,
) -> Vec<(String, Result<usize, String>)> {
    assert!(max_concurrency > 0, "max_concurrency must be greater than zero");

    let mut set = JoinSet::new();
    let semaphore = Arc::new(Semaphore::new(max_concurrency));

    for path in paths {
        let permit = Arc::clone(&semaphore)
            .acquire_owned()
            .await
            .expect("the semaphore is never closed");
        set.spawn(async move {
            // why: the permit lives in the task, so it is released exactly when the
            // task finishes -- including when the task panics.
            let _permit = permit;
            let result = process_file(&path).await;
            (path, result)
        });
    }

    let mut results = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined {
            Ok(pair) => results.push(pair),
            // why: a panicked task must not lose the result count -- the caller gets
            // an error entry, not a missing one. Only a bug inside the task can
            // reach here, but silence here would be a bug of its own.
            Err(join_error) => results.push((
                String::from("<panicked task>"),
                Err(format!("task panicked: {join_error}")),
            )),
        }
    }

    results
}

#[tokio::main]
async fn main() {
    let dir = std::env::temp_dir().join(format!("async_worker_pool_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");

    let mut paths = Vec::new();
    for file in 0..10u32 {
        let path = dir.join(format!("file_{file}.txt"));
        let body: String = (0..=file * 10).map(|n| format!("line {n}\n")).collect();
        std::fs::write(&path, body).expect("write file");
        paths.push(path.to_string_lossy().into_owned());
    }
    paths.push(dir.join("does_not_exist.txt").to_string_lossy().into_owned());

    let start = std::time::Instant::now();
    let results = process_all_files(paths, 4).await;
    let elapsed = start.elapsed();

    println!(
        "processed {} tasks in {:?} (max 4 concurrent)",
        results.len(),
        elapsed
    );
    for (path, result) in &results {
        let name = path.rsplit('/').next().unwrap_or(path);
        match result {
            Ok(lines) => println!("  ok    {name:<20} {lines} lines"),
            Err(error) => println!("  error {name:<20} {error}"),
        }
    }

    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(test)]
mod tests {
    use super::{process_all_files, process_file};
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "async_worker_pool_{tag}_{}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_file(dir: &Path, name: &str, lines: usize) -> String {
        let path = dir.join(name);
        let body: String = (0..lines).map(|n| format!("line {n}\n")).collect();
        std::fs::write(&path, body).expect("write file");
        path.to_string_lossy().into_owned()
    }

    #[tokio::test]
    async fn counts_the_lines_of_a_file() {
        let dir = temp_dir("single");
        let path = write_file(&dir, "a.txt", 3);
        assert_eq!(process_file(&path).await, Ok(3));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_empty_file_has_zero_lines() {
        let dir = temp_dir("empty");
        let path = write_file(&dir, "empty.txt", 0);
        assert_eq!(process_file(&path).await, Ok(0));
        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn a_missing_file_reports_its_own_path() {
        let dir = temp_dir("missing");
        let missing = dir.join("nope.txt").to_string_lossy().into_owned();

        let error = process_file(&missing).await.expect_err("must fail");
        // The path is asserted, not the OS wording: that differs by platform and
        // locale, and the whole point of the error is that it names the input.
        assert!(error.contains("nope.txt"), "{error}");

        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn every_path_is_reported_exactly_once() {
        let dir = temp_dir("all");
        let a = write_file(&dir, "a.txt", 1);
        let b = write_file(&dir, "b.txt", 2);
        let missing = dir.join("missing.txt").to_string_lossy().into_owned();
        let inputs = vec![a.clone(), b.clone(), missing.clone()];

        let results = process_all_files(inputs.clone(), 2).await;
        assert_eq!(results.len(), inputs.len());

        let mut seen: Vec<String> = results.iter().map(|(path, _)| path.clone()).collect();
        seen.sort();
        let mut expected = inputs;
        expected.sort();
        assert_eq!(seen, expected, "completion order must not lose a path");

        for (path, result) in &results {
            match path.as_str() {
                p if p == a => assert_eq!(*result.as_ref().expect("ok"), 1),
                p if p == b => assert_eq!(*result.as_ref().expect("ok"), 2),
                _ => assert!(result.is_err(), "the missing file must fail"),
            }
        }

        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn concurrency_of_one_still_completes_everything() {
        let dir = temp_dir("serial");
        let paths: Vec<String> = (0..5)
            .map(|i| write_file(&dir, &format!("f{i}.txt"), i + 1))
            .collect();

        let results = process_all_files(paths, 1).await;
        assert_eq!(results.len(), 5);

        let mut counts: Vec<usize> = results
            .iter()
            .map(|(_, result)| *result.as_ref().expect("all succeed"))
            .collect();
        counts.sort_unstable();
        assert_eq!(counts, vec![1, 2, 3, 4, 5]);

        std::fs::remove_dir_all(dir).ok();
    }

    #[tokio::test]
    async fn an_empty_input_yields_no_results() {
        assert!(process_all_files(Vec::new(), 4).await.is_empty());
    }

    #[tokio::test]
    #[should_panic(expected = "max_concurrency must be greater than zero")]
    async fn zero_concurrency_is_rejected() {
        // Zero permits would deadlock on the first `acquire_owned`, so it has to be
        // refused before any task is spawned.
        let _ = process_all_files(Vec::new(), 0).await;
    }
}
