//! HashMap/BTreeMap, iterator adapters and closures.

use std::collections::BTreeMap;

pub fn word_frequency(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.to_lowercase()).or_insert(0) += 1;
    }
    counts
}

pub fn top_n(frequencies: &BTreeMap<String, usize>, n: usize) -> Vec<(String, usize)> {
    let mut rows: Vec<_> = frequencies.iter().map(|(k, v)| (k.clone(), *v)).collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.truncate(n);
    rows
}

pub fn sum_even_squares(values: &[i32]) -> i32 {
    values.iter()
        .copied()
        .filter(|value| value % 2 == 0)
        .map(|value| value * value)
        .sum()
}

pub fn apply_n(mut value: i32, n: usize, mut f: impl FnMut(i32) -> i32) -> i32 {
    for _ in 0..n {
        value = f(value);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_orders() {
        let counts = word_frequency("b a b");
        assert_eq!(counts.get("b"), Some(&2));
        assert_eq!(top_n(&counts, 2), vec![("b".into(), 2), ("a".into(), 1)]);
    }

    #[test]
    fn lazy_pipeline() {
        assert_eq!(sum_even_squares(&[1, 2, 3, 4]), 20);
        assert_eq!(apply_n(1, 4, |value| value * 2), 16);
    }
}
