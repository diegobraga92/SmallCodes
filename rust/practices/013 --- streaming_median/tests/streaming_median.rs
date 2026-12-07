use streaming_median::MedianFinder;

#[test]
fn median_of_empty_is_none() {
    let finder = MedianFinder::new();
    assert_eq!(finder.median(), None);
    assert!(finder.is_empty());
}

#[test]
fn odd_and_even_counts() {
    let mut finder = MedianFinder::new();
    for v in [5, 15, 1, 3] {
        finder.add(v);
    }
    // sorted: 1 3 5 15 -> (3 + 5) / 2 = 4
    assert_eq!(finder.median(), Some(4.0));
    finder.add(8); // sorted: 1 3 5 8 15 -> 5
    assert_eq!(finder.median(), Some(5.0));
    assert_eq!(finder.len(), 5);
}

#[test]
fn matches_bruteforce_on_sequence() {
    let stream = [7, 1, 9, 3, 5, 11, 2];
    let mut finder = MedianFinder::new();
    let mut seen = Vec::new();
    for &v in &stream {
        finder.add(v);
        seen.push(v);
        seen.sort();
        let expected = if seen.len() % 2 == 1 {
            seen[seen.len() / 2] as f64
        } else {
            let mid = seen.len() / 2;
            (seen[mid - 1] + seen[mid]) as f64 / 2.0
        };
        assert_eq!(finder.median(), Some(expected), "after adding {v}");
    }
}
