//! A text index whose results borrow the *text*, not the index.
//!
//! Everything here is about one lifetime decision: `find_first` returns `&'a str`
//! tied to the string passed to `new`, not to `&self`. The matches therefore
//! outlive the finder -- you can drop it and keep using them -- because nothing in
//! a match points at the finder's own fields.

/// A borrowed view over `text` that answers "where does this appear?".
pub struct TextFinder<'a> {
    text: &'a str,
}

impl<'a> TextFinder<'a> {
    /// Wraps `text`. No allocation, no copy: the finder borrows.
    pub fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The text being searched.
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The first occurrence of `keyword`, as a slice of the original text.
    ///
    /// Returns `&'a str` rather than `&str`: the slice points into `text`, so its
    /// lifetime is the *text's*, not the finder's. Writing the return type as an
    /// elided `&str` would tie it to `&self` and force the finder to stay alive
    /// for as long as any match does, for no reason.
    pub fn find_first(&self, keyword: &str) -> Option<&'a str> {
        // why: `find` gives a byte offset, and slicing at `offset + keyword.len()`
        // is safe because both ends are char boundaries (the keyword matched
        // there). Returning the *source* slice, not the keyword, means callers can
        // compare it to other text from the same buffer.
        self.text
            .find(keyword)
            .map(|start| &self.text[start..start + keyword.len()])
    }

    /// Every occurrence, non-overlapping and in order.
    ///
    /// `match_indices` resumes after each match, so `"aaaa"` searched for `"aa"`
    /// yields two matches, not three. Overlapping matches need a hand-rolled scan
    /// that advances by one byte (`char_indices` + `starts_with`).
    pub fn find_many(&self, keyword: &str) -> Vec<&'a str> {
        self.text
            .match_indices(keyword)
            .map(|(_start, matched)| matched)
            .collect()
    }
}

fn main() {
    let text = String::from("the quick brown fox jumps over the lazy dog");
    let finder = TextFinder::new(&text);

    let first = finder.find_first("the");
    let all = finder.find_many("the");

    // why: the finder can go away here. `first` and `all` borrow `text`, which is
    // still alive -- this is the property the type system is advertising.
    drop(finder);

    println!("first = {first:?}, all = {all:?}");
    assert_eq!(first, Some("the"));
    assert_eq!(all, vec!["the", "the"]);
}

#[cfg(test)]
mod tests {
    use super::TextFinder;

    const TEXT: &str = "the quick brown fox jumps over the lazy dog";

    #[test]
    fn finds_the_first_occurrence() {
        let finder = TextFinder::new(TEXT);
        assert_eq!(finder.find_first("quick"), Some("quick"));
        assert_eq!(finder.find_first("the"), Some("the"));
        assert_eq!(finder.find_first("dog"), Some("dog"));
    }

    #[test]
    fn missing_keyword_is_none_and_an_empty_vec() {
        let finder = TextFinder::new(TEXT);
        assert_eq!(finder.find_first("cat"), None);
        assert!(finder.find_many("cat").is_empty());
    }

    #[test]
    fn finds_every_non_overlapping_occurrence_in_order() {
        let finder = TextFinder::new(TEXT);
        assert_eq!(finder.find_many("the"), vec!["the", "the"]);
        assert_eq!(finder.find_many("o"), vec!["o", "o", "o", "o"]);
    }

    #[test]
    fn overlapping_matches_are_not_reported() {
        // "aaaa" contains "aa" three times if you allow overlap, two if you do not.
        let finder = TextFinder::new("aaaa");
        assert_eq!(finder.find_many("aa"), vec!["aa", "aa"]);
    }

    #[test]
    fn matches_outlive_the_finder() {
        let text = String::from("the quick brown fox");
        let first;
        {
            let finder = TextFinder::new(&text);
            first = finder.find_first("quick");
        }
        // The finder is gone; the slice still borrows `text`.
        assert_eq!(first, Some("quick"));
    }

    #[test]
    fn unicode_matches_are_whole_characters() {
        let finder = TextFinder::new("café au lait");
        assert_eq!(finder.find_first("é"), Some("é"));
        assert_eq!(finder.find_many("é"), vec!["é"]);
    }

    #[test]
    fn empty_keyword_matches_the_start() {
        let finder = TextFinder::new("abc");
        assert_eq!(finder.find_first(""), Some(""));
    }
}
