//! Two takes on text: a zero-copy CSV reader that borrows slices straight out of
//! the input (no `String` per field), and regex-based extraction for the messy
//! cases.

use regex::Regex;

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
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty());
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
