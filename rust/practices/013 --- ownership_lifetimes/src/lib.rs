//! Borrowing, moves and explicit lifetimes.

pub fn longest<'a>(left: &'a str, right: &'a str) -> &'a str {
    if left.len() >= right.len() { left } else { right }
}

pub fn first_word(input: &str) -> &str {
    input.split_whitespace().next().unwrap_or("")
}

pub struct WordParser<'a> {
    input: &'a str,
    position: usize,
}

impl<'a> WordParser<'a> {
    pub fn new(input: &'a str) -> Self {
        Self { input, position: 0 }
    }

    pub fn next_word(&mut self) -> Option<&'a str> {
        let rest = &self.input[self.position..];
        let start = rest.find(|c: char| !c.is_whitespace())?;
        let rest = &rest[start..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        self.position += start + end + usize::from(end < rest.len());
        Some(&rest[..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_the_longer_borrow() {
        let owner = String::from("longer");
        let result = {
            let borrowed = "short";
            longest(&owner, borrowed)
        };
        assert_eq!(result, "longer");
    }

    #[test]
    fn parser_borrows_without_copying() {
        let text = String::from("  alpha beta  gamma");
        let mut parser = WordParser::new(&text);
        assert_eq!(parser.next_word(), Some("alpha"));
        assert_eq!(parser.next_word(), Some("beta"));
        assert_eq!(parser.next_word(), Some("gamma"));
        assert_eq!(parser.next_word(), None);
    }
}
