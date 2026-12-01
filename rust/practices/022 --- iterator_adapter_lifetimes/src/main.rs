//! A borrowing tokenizer: an iterator whose items are slices of its input.
//!
//! The lifetime is the whole item. `Tokenize<'a>` borrows a `&'a str` and yields
//! `Token<'a>` -- tied to the *text*, not to the iterator -- so tokens can outlive
//! the tokenizer that produced them. That only compiles because `Item` names `'a`
//! explicitly; eliding it would tie every token to `&self` and force the adapter to
//! live as long as its output for no reason.
//!
//! Two properties make it zero-copy, and both are tested:
//!
//! * every offset comes from `char_indices`, so slicing never lands inside a
//!   multi-byte character;
//! * nothing is allocated -- a token is a `usize` plus a borrowed slice.
//!
//! Complexity: `O(n)` over the input in total, `O(1)` extra space.

/// One token: the byte offset where it starts, and the slice itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    /// Byte offset of `text` within the original input.
    pub start: usize,
    /// The token, borrowed from the input.
    pub text: &'a str,
}

/// Yields maximal runs of alphanumeric characters and `_`, skipping everything else.
///
/// "Alphanumeric" is Unicode-wide (`char::is_alphanumeric`), so an accented word is
/// one token and a run of CJK characters is one token.
pub struct Tokenize<'a> {
    text: &'a str,
    /// Byte offset of the next unexamined character. Always on a char boundary.
    cursor: usize,
}

/// Tokenizes `text` without copying it.
pub fn tokens(text: &str) -> Tokenize<'_> {
    Tokenize { text, cursor: 0 }
}

impl<'a> Tokenize<'a> {
    /// Same as [`tokens`], for callers that prefer a constructor.
    pub fn new(text: &'a str) -> Self {
        Self { text, cursor: 0 }
    }

    /// The input, borrowable at the token lifetime.
    pub fn source(&self) -> &'a str {
        self.text
    }
}

/// Whether `c` continues a token.
///
/// why: `_` is included even though it is not alphanumeric -- in code, `bar_baz` is
/// one identifier, and a tokenizer that splits it is useless for its main use.
/// Symbols such as `+` or an emoji are separators: they are not alphanumeric.
fn is_token_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl<'a> Iterator for Tokenize<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        // why: work on the *remaining* slice and add the cursor to every offset.
        // Slicing the original string at a computed index is a panic waiting for the
        // first multi-byte character; `char_indices` yields boundaries only.
        let rest = &self.text[self.cursor..];

        let start_in_rest = rest.char_indices().find(|(_, c)| is_token_char(*c))?.0;
        let from_start = &rest[start_in_rest..];

        let length = from_start
            .char_indices()
            .find(|(_, c)| !is_token_char(*c))
            .map_or(from_start.len(), |(index, _)| index);

        let start = self.cursor + start_in_rest;
        self.cursor = start + length;

        Some(Token {
            start,
            text: &self.text[start..self.cursor],
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // why: (0, None) rather than a guess. A token is at least one character, so a
        // maximum exists -- but handing `collect` a bound it cannot trust makes it
        // reserve for the worst case, and an honest "unknown" is cheaper.
        (0, None)
    }
}

// why: once `next()` returns `None` it must keep returning `None`. Declaring it lets
// adapters such as `chain` and `zip` stop probing an exhausted text.
impl std::iter::FusedIterator for Tokenize<'_> {}

fn main() {
    let input = "let x = foo(42, bar_baz); // 3 + 4 * 2";
    let found: Vec<(usize, &str)> = tokens(input).map(|t| (t.start, t.text)).collect();
    println!("{input}\n{found:?}");

    // The token borrows the input, so it survives the tokenizer being dropped.
    let first = tokens(input).next();
    assert_eq!(first.map(|t| t.text), Some("let"));
}

#[cfg(test)]
mod tests {
    use super::{Token, tokens};

    #[test]
    fn splits_on_punctuation_and_whitespace() {
        let found: Vec<&str> = tokens("let x = foo(42, bar_baz);")
            .map(|t| t.text)
            .collect();
        assert_eq!(found, vec!["let", "x", "foo", "42", "bar_baz"]);
    }

    #[test]
    fn offsets_slice_back_to_the_token() {
        let text = "one, two;three";
        for token in tokens(text) {
            // The offset is only useful if it can be used to slice the input.
            assert_eq!(&text[token.start..token.start + token.text.len()], token.text);
        }
    }

    #[test]
    fn multibyte_characters_are_whole_tokens() {
        // Every one of these would panic if the offsets were byte-guessed. The emoji is
        // a separator (`is_alphanumeric` is false for it), so the run restarts at `x`.
        let text = "caf\u{e9}, \u{fc}ber \u{4e2d}\u{6587} \u{1f600}x";
        let found: Vec<&str> = tokens(text).map(|t| t.text).collect();
        assert_eq!(found, vec!["caf\u{e9}", "\u{fc}ber", "\u{4e2d}\u{6587}", "x"]);
    }

    #[test]
    fn underscore_is_part_of_a_token() {
        // Found while writing this item: `is_alphanumeric` alone splits identifiers.
        assert_eq!(
            tokens("bar_baz __init__ a_1").map(|t| t.text).collect::<Vec<_>>(),
            vec!["bar_baz", "__init__", "a_1"]
        );
    }

    #[test]
    fn empty_and_punctuation_only_input_yield_nothing() {
        for text in ["", "   ", "!!!", "\n\t;,."] {
            assert_eq!(tokens(text).count(), 0, "input = {text:?}");
        }
    }

    #[test]
    fn tokens_outlive_the_tokenizer() {
        let text = String::from("alpha beta");
        let first;
        {
            let mut tokenizer = tokens(&text);
            first = tokenizer.next();
        }
        assert_eq!(first, Some(Token { start: 0, text: "alpha" }));
    }

    #[test]
    fn stays_finished_after_exhaustion() {
        let mut tokenizer = tokens("one");
        assert!(tokenizer.next().is_some());
        for _ in 0..3 {
            assert_eq!(tokenizer.next(), None);
        }
    }

    #[test]
    fn composes_with_other_adapters() {
        let text = "a bb ccc dd";
        let lengths: Vec<usize> = tokens(text).map(|t| t.text.len()).collect();
        assert_eq!(lengths, vec![1, 2, 3, 2]);

        let longest = tokens(text).max_by_key(|t| t.text.len()).map(|t| t.text);
        assert_eq!(longest, Some("ccc"));

        let zipped: Vec<(&str, usize)> = tokens(text).map(|t| (t.text, t.start)).collect();
        assert_eq!(zipped[1], ("bb", 2));
    }

    #[test]
    fn source_is_the_whole_input_after_partial_consumption() {
        // `source()` returns `&'a str`, not `&self`, so progress cannot truncate it.
        let text = "x y";
        let mut tokenizer = tokens(text);
        tokenizer.next();
        assert_eq!(tokenizer.source(), "x y");
        assert_eq!(tokens(tokenizer.source()).count(), 2);
    }

    #[test]
    fn reported_offsets_are_exact_and_ordered() {
        let text = "abc,def";
        let found: Vec<Token<'_>> = tokens(text).collect();
        assert_eq!(
            found,
            vec![
                Token { start: 0, text: "abc" },
                Token { start: 4, text: "def" },
            ]
        );
        assert!(found.windows(2).all(|pair| pair[0].start < pair[1].start));
    }
}
