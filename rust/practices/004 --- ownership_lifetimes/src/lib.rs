//! Borrowing instead of cloning. Every function here returns slices that point
//! into its input, with the lifetime spelled out so the borrow checker can prove
//! nothing is used after the data is gone.

/// The first whitespace-delimited word, borrowed from `input` (or the whole
/// input if there is no whitespace). `''` on empty input.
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
            // `find` is relative to the remaining slice, so advance the cursor.
            if let Some(pos) = text[offset..].find(word) {
                offset += pos;
            }
            entries.push((offset, word));
            offset += word.len();
        }
        WordIndex { entries }
    }

    /// Total number of indexed words.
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
