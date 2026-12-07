//! Data parallelism with scoped threads: no `'static` bounds, no external crate.
//! `thread::scope` lets the workers borrow the input slice and the closure.

use std::thread;

/// Map `f` over `data` using up to `workers` scoped threads, preserving order.
pub fn parallel_map<T, R, F>(data: &[T], workers: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if data.is_empty() {
        return Vec::new();
    }
    let workers = workers.clamp(1, data.len());
    let chunk_size = data.len().div_ceil(workers);
    // `thread::scope` lets the workers borrow `data` and `f` without `'static`.
    thread::scope(|scope| {
        let handles: Vec<_> = data
            .chunks(chunk_size)
            .map(|chunk| scope.spawn(|| chunk.iter().map(|item| f(item)).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("worker panicked"))
            .collect()
    })
}

/// Parallel sum via [`parallel_map`].
pub fn parallel_sum(data: &[i64], workers: usize) -> i64 {
    parallel_map(data, workers, |&x| x).into_iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_order() {
        let data: Vec<u64> = (0..1000).collect();
        let out = parallel_map(&data, 4, |&x| x * x);
        assert_eq!(out.len(), 1000);
        assert_eq!(out[10], 100);
        assert_eq!(out[999], 999 * 999);
    }

    #[test]
    fn sum_matches_serial() {
        let data: Vec<i64> = (1..=1000).collect();
        assert_eq!(parallel_sum(&data, 8), data.iter().sum());
        assert_eq!(parallel_sum(&[], 4), 0);
    }

    #[test]
    fn single_worker_matches_many() {
        let data: Vec<i64> = (1..=50).collect();
        assert_eq!(parallel_map(&data, 1, |&x| x + 1), parallel_map(&data, 8, |&x| x + 1));
    }
}
