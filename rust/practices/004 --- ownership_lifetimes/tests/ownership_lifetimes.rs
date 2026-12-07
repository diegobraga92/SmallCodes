use ownership_lifetimes::*;

#[test]
fn first_word_borrows() {
    assert_eq!(first_word("hello world"), "hello");
    assert_eq!(first_word("   "), "");
}

#[test]
fn longest_returns_a_borrow() {
    let owned = String::from("longer");
    {
        let chosen = longest(owned.as_str(), "short");
        assert_eq!(chosen, "longer");
    }
    assert_eq!(owned, "longer"); // still owned here, the borrow ended
}

#[test]
fn split_once_borrows_halves() {
    let (key, value) = split_once_str("k=v", '=');
    assert_eq!((key, value), ("k", "v"));
    let (whole, rest) = split_once_str("no-delim", ':');
    assert_eq!((whole, rest), ("no-delim", ""));
}

#[test]
fn word_index_tracks_offsets() {
    let text = "the quick  brown fox";
    let index = WordIndex::build(text);
    assert_eq!(index.len(), 4);
    assert!(!index.is_empty());
    assert_eq!(index.offset_of("quick"), Some(4));
    assert_eq!(index.offset_of("brown"), Some(11));
    assert_eq!(index.offset_of("missing"), None);
    // Prove the slices still point into `text`.
    let offset = index.offset_of("fox").unwrap();
    assert_eq!(&text[offset..offset + 3], "fox");
}
