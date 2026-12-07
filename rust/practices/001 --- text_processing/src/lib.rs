//! Text processing end to end: borrowing helpers that return slices straight out
//! of their input (no `String` per field), a zero-copy [`Csv`] reader, a
//! [`WordIndex`] whose entries point into the source text, and regex-based
//! extraction for the messy cases.

use regex::Regex;

/// The first whitespace-delimited word, borrowed from `input` (or the whole
/// input if there is no whitespace). `""` on empty input.
pub fn first_word(input: &str) -> &str {
    input.split_whitespace().next().unwrap_or("")
}

/// The longer of two string slices; both must live at least as long as `'a`.
pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

/// Split `text` at the first `delimiter`, returning the two borrowed halves.
pub fn split_once_str<'a>(text: &'a str, delimiter: char) -> (&'a str, &'a str) {
    text.split_once(delimiter).unwrap_or((text, ""))
}

/// An index of the byte offsets of every word in a text. The `&'a str` slices
/// borrow from `text`, so the index cannot outlive its source.
#[derive(Debug)]
pub struct WordIndex<'a> {
    entries: Vec<(usize, &'a str)>,
}

impl<'a> WordIndex<'a> {
    /// Scan `text` once, recording each word's starting byte offset.
    pub fn build(text: &'a str) -> Self {
        let mut entries = Vec::new();
        let mut offset = 0usize;
        for word in text.split_whitespace() {
            if let Some(pos) = text[offset..].find(word) {
                offset += pos;
            }
            entries.push((offset, word));
            offset += word.len();
        }
        WordIndex { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Byte offset of the first occurrence of `word`.
    pub fn offset_of(&self, word: &str) -> Option<usize> {
        self.entries.iter().find(|(_, w)| *w == word).map(|(o, _)| *o)
    }
}

/// A parsed CSV whose fields are slices of the original `text`.
#[derive(Debug)]
pub struct Csv<'a> {
    header: Vec<&'a str>,
    rows: Vec<Vec<&'a str>>,
}

impl<'a> Csv<'a> {
    /// Split on newlines then commas, trimming each field. Blank lines are
    /// ignored; the first surviving line is the header.
    pub fn parse(text: &'a str) -> Self {
        let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
        let header = lines
            .next()
            .map(|h| h.split(',').map(str::trim).collect())
            .unwrap_or_default();
        let rows = lines
            .map(|line| line.split(',').map(str::trim).collect())
            .collect();
        Csv { header, rows }
    }

    pub fn header(&self) -> &[&'a str] {
        &self.header
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// Every value in the named column, borrowing from `text`.
    pub fn column(&self, name: &str) -> Option<Vec<&'a str>> {
        let index = self.header.iter().position(|&h| h == name)?;
        Some(
            self.rows
                .iter()
                .filter_map(|row| row.get(index).copied())
                .collect(),
        )
    }
}

/// Every e-mail-looking substring, in order of appearance.
pub fn extract_emails(text: &str) -> Vec<String> {
    let re = Regex::new(r"[\w.+-]+@[\w-]+\.[\w.-]+").expect("valid email regex");
    re.find_iter(text).map(|m| m.as_str().to_string()).collect()
}

/// Split a string on runs of any delimiter characters, dropping empty pieces.
pub fn split_on_any<'a>(text: &'a str, delimiters: &[char]) -> Vec<&'a str> {
    text.split(delimiters)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(owned, "longer");
    }

    #[test]
    fn split_once_borrows_halves() {
        assert_eq!(split_once_str("k=v", '='), ("k", "v"));
        assert_eq!(split_once_str("no-delim", ':'), ("no-delim", ""));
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
        let offset = index.offset_of("fox").unwrap();
        assert_eq!(&text[offset..offset + 3], "fox");
    }

    #[test]
    fn csv_borrows_fields() {
        let text = "name, age\nAda, 36\nGrace, 85\n";
        let csv = Csv::parse(text);
        assert_eq!(csv.header(), &["name", "age"]);
        assert_eq!(csv.row_count(), 2);
        assert_eq!(csv.column("age"), Some(vec!["36", "85"]));
        assert_eq!(csv.column("missing"), None);
    }

    #[test]
    fn csv_ignores_blank_lines() {
        let csv = Csv::parse("a,b\n\n1,2\n\n");
        assert_eq!(csv.header(), &["a", "b"]);
        assert_eq!(csv.row_count(), 1);
    }

    #[test]
    fn extracts_emails() {
        let text = "ping ada@example.com and grace.hopper@navy.mil, not @home";
        assert_eq!(
            extract_emails(text),
            ["ada@example.com", "grace.hopper@navy.mil"]
        );
    }

    #[test]
    fn splits_on_many_delimiters() {
        assert_eq!(split_on_any("a, b;c ; ;d", &[',', ';']), ["a", "b", "c", "d"]);
    }
}
