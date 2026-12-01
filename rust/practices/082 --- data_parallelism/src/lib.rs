//! Rayon-style parallel map and reduce with scoped threads.

use std::thread;

pub fn parallel_map<T, R, F>(input: &[T], workers: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if input.is_empty() {
        return Vec::new();
    }
    let workers = workers.max(1).min(input.len().max(1));
    let chunk = input.len().div_ceil(workers);
    let mut output: Vec<Option<R>> = (0..input.len()).map(|_| None).collect();
    thread::scope(|scope| {
        for (input_chunk, output_chunk) in input.chunks(chunk).zip(output.chunks_mut(chunk)) {
            let f = &f;
            scope.spawn(move || {
                for (slot, value) in output_chunk.iter_mut().zip(input_chunk) {
                    *slot = Some(f(value));
                }
            });
        }
    });
    output.into_iter().map(|value| value.expect("every slot is filled")).collect()
}

pub fn parallel_sum(input: &[i64], workers: usize) -> i64 {
    parallel_map(input, workers, |value| *value).into_iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_order_for_any_worker_count() {
        let input: Vec<_> = (0..100).collect();
        for workers in [1, 2, 4, 8, 128] {
            let output = parallel_map(&input, workers, |value| value * value);
            assert_eq!(output, input.iter().map(|value| value * value).collect::<Vec<_>>());
        }
        assert!(parallel_map::<i32, i32, _>(&[], 4, |value| *value).is_empty());
    }

    #[test]
    fn reduces_safely() {
        assert_eq!(parallel_sum(&[1, 2, 3, 4, 5], 4), 15);
    }
}
