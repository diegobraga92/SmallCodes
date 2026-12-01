//! An integer expression evaluator: `3 + 4 * 2` is 11, `(3 + 4) * 2` is 14.
//!
//! The shape is the classic three stages, kept in one file because they are only
//! meaningful together:
//!
//! 1. **Lex** (`lex`) turns the text into tokens that carry their byte offset, so every
//!    later error can point at the character that caused it.
//! 2. **Parse** (`Parser`) is recursive descent over one token of lookahead, with the
//!    precedence table encoded entirely in the call graph:
//!    `expression -> term -> factor`.
//! 3. **Evaluate** happens *during* parsing -- no AST. For an expression language with no
//!    variables there is nothing to revisit, so building a tree would allocate for no gain.
//!    The price is that there is no re-evaluation or optimisation pass: see the README.
//!
//! All arithmetic is checked: `i64` overflow is an error, not a panic and not a wrap.
//!
//! Complexity: lexing O(n), parsing O(tokens) with O(depth) stack for parentheses.

use std::fmt;

/// Everything that can go wrong, with the byte offset of the offending character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalError {
    /// A character that is not part of the language.
    UnexpectedChar { ch: char, offset: usize },
    /// A digit run that does not fit in `i64`.
    NumberTooLarge { offset: usize },
    /// A token that cannot start a factor, e.g. the `*` in `3 * * 4`.
    UnexpectedToken { offset: usize },
    /// Input ended where a factor was expected, e.g. `3 +`.
    UnexpectedEnd,
    /// A `(` that never closed.
    UnclosedParen { offset: usize },
    /// A `)` where something else was expected, e.g. `(1 2)`.
    ExpectedClose { offset: usize },
    /// Tokens after a complete expression, e.g. `1 2`.
    TrailingToken { offset: usize },
    /// Division by zero.
    DivisionByZero { offset: usize },
    /// `i64` overflow in the named operation.
    Overflow {
        operation: &'static str,
        offset: usize,
    },
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::UnexpectedChar { ch, offset } => {
                write!(f, "unexpected character {ch:?} at byte {offset}")
            }
            Self::NumberTooLarge { offset } => write!(f, "number too large at byte {offset}"),
            Self::UnexpectedToken { offset } => write!(f, "unexpected token at byte {offset}"),
            Self::UnexpectedEnd => write!(f, "expression ended early"),
            Self::UnclosedParen { offset } => write!(f, "unclosed '(' at byte {offset}"),
            Self::ExpectedClose { offset } => write!(f, "expected ')' at byte {offset}"),
            Self::TrailingToken { offset } => write!(f, "trailing input at byte {offset}"),
            Self::DivisionByZero { offset } => write!(f, "division by zero at byte {offset}"),
            Self::Overflow { operation, offset } => {
                write!(f, "i64 overflow in '{operation}' at byte {offset}")
            }
        }
    }
}

impl std::error::Error for EvalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Number(i64),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
}

#[derive(Debug, Clone, Copy)]
struct Token {
    kind: TokenKind,
    /// Byte offset in the source, used for every error message.
    offset: usize,
}

/// Splits the input into tokens, rejecting anything outside the language.
fn lex(input: &str) -> Result<Vec<Token>, EvalError> {
    let mut tokens = Vec::new();
    let mut chars = input.char_indices().peekable();

    while let Some((offset, ch)) = chars.next() {
        let kind = match ch {
            // why: whitespace is a separator, never a token -- so `1 2` is a *trailing
            // token* error rather than a silent `12`, and `1+2` needs no spaces.
            ch if ch.is_whitespace() => continue,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '(' => TokenKind::Open,
            ')' => TokenKind::Close,
            '0'..='9' => {
                // why: consume the whole digit run here rather than one digit per token.
                // The parser then never has to care about multi-digit numbers, and a run
                // that overflows is reported once, at its start.
                let mut end = offset + ch.len_utf8();
                while let Some(&(next, digit)) = chars.peek() {
                    if !digit.is_ascii_digit() {
                        break;
                    }
                    end = next + digit.len_utf8();
                    chars.next();
                }
                let value = input[offset..end]
                    .parse::<i64>()
                    .map_err(|_| EvalError::NumberTooLarge { offset })?;
                TokenKind::Number(value)
            }
            other => return Err(EvalError::UnexpectedChar { ch: other, offset }),
        };
        tokens.push(Token { kind, offset });
    }

    Ok(tokens)
}

/// Recursive descent over the token slice, evaluating as it goes.
///
/// The grammar is the precedence table:
///
/// ```text
/// expression := term (('+' | '-') term)*
/// term       := factor (('*' | '/') factor)*
/// factor     := '-' factor | '(' expression ')' | number
/// ```
struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    /// `expression := term (('+' | '-') term)*` -- lowest precedence, left-associative.
    fn expression(&mut self) -> Result<i64, EvalError> {
        let mut value = self.term()?;
        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Plus | TokenKind::Minus => {
                    self.pos += 1;
                    let rhs = self.term()?;
                    // why: left-associativity comes from folding into `value` inside the
                    // loop -- `10 - 3 - 2` is `(10 - 3) - 2`, not `10 - (3 - 2)`.
                    value = if token.kind == TokenKind::Plus {
                        value.checked_add(rhs).ok_or(EvalError::Overflow {
                            operation: "+",
                            offset: token.offset,
                        })?
                    } else {
                        value.checked_sub(rhs).ok_or(EvalError::Overflow {
                            operation: "-",
                            offset: token.offset,
                        })?
                    };
                }
                _ => break,
            }
        }
        Ok(value)
    }

    /// `term := factor (('*' | '/') factor)*` -- binds tighter than `+`/`-`.
    fn term(&mut self) -> Result<i64, EvalError> {
        let mut value = self.factor()?;
        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Star | TokenKind::Slash => {
                    self.pos += 1;
                    let rhs = self.factor()?;
                    value = if token.kind == TokenKind::Star {
                        value.checked_mul(rhs).ok_or(EvalError::Overflow {
                            operation: "*",
                            offset: token.offset,
                        })?
                    } else {
                        if rhs == 0 {
                            // why: an explicit error instead of `checked_div`'s `None`,
                            // so a divide-by-zero is distinguishable from i64::MIN / -1.
                            return Err(EvalError::DivisionByZero {
                                offset: token.offset,
                            });
                        }
                        value.checked_div(rhs).ok_or(EvalError::Overflow {
                            operation: "/",
                            offset: token.offset,
                        })?
                    };
                }
                _ => break,
            }
        }
        Ok(value)
    }

    /// `factor := '-' factor | '(' expression ')' | number`.
    fn factor(&mut self) -> Result<i64, EvalError> {
        let token = self.peek().ok_or(EvalError::UnexpectedEnd)?;
        self.pos += 1;

        match token.kind {
            TokenKind::Number(value) => Ok(value),
            TokenKind::Minus => {
                // why: unary minus recurses into `factor`, so `--3` and `-(2 + 3)` both
                // parse and it binds tighter than `*`: `-2 * 3` is `(-2) * 3`.
                let value = self.factor()?;
                value.checked_neg().ok_or(EvalError::Overflow {
                    operation: "neg",
                    offset: token.offset,
                })
            }
            TokenKind::Open => {
                let value = self.expression()?;
                match self.peek() {
                    Some(Token {
                        kind: TokenKind::Close,
                        ..
                    }) => {
                        self.pos += 1;
                        Ok(value)
                    }
                    Some(other) => Err(EvalError::ExpectedClose {
                        offset: other.offset,
                    }),
                    None => Err(EvalError::UnclosedParen {
                        offset: token.offset,
                    }),
                }
            }
            _ => Err(EvalError::UnexpectedToken {
                offset: token.offset,
            }),
        }
    }
}

/// Evaluates `input`, e.g. `"(3 + 4) * 2"` -> `14`.
///
/// # Errors
/// Returns [`EvalError`] for anything outside the language, for a trailing token, and for
/// arithmetic that would overflow `i64`.
pub fn evaluate(input: &str) -> Result<i64, EvalError> {
    let tokens = lex(input)?;
    if tokens.is_empty() {
        return Err(EvalError::UnexpectedEnd);
    }

    let mut parser = Parser::new(&tokens);
    let value = parser.expression()?;
    // why: a complete parse must consume everything. Without this check `1 2` would
    // evaluate to `1` and the `2` would vanish silently.
    if let Some(token) = parser.peek() {
        return Err(EvalError::TrailingToken {
            offset: token.offset,
        });
    }
    Ok(value)
}

fn main() {
    for input in ["3 + 4 * 2", "(3 + 4) * 2", "10 - 3 - 2", "-2 * 3", "7 / 2"] {
        match evaluate(input) {
            Ok(value) => println!("{input:>12} = {value}"),
            Err(error) => println!("{input:>12} ! {error}"),
        }
    }
    println!("{:?}", evaluate("1 / 0"));
}

#[cfg(test)]
mod tests {
    use super::{EvalError, evaluate};

    /// Evaluates, failing the test with the expression that did not parse.
    fn ok(input: &str) -> i64 {
        evaluate(input).unwrap_or_else(|error| panic!("{input:?} failed: {error}"))
    }

    #[test]
    fn multiplication_binds_tighter_than_addition() {
        assert_eq!(ok("3 + 4 * 2"), 11);
        assert_eq!(ok("4 * 2 + 3"), 11);
        assert_eq!(ok("2 * 3 + 4 * 5"), 26);
    }

    #[test]
    fn operators_are_left_associative() {
        assert_eq!(ok("10 - 3 - 2"), 5);
        assert_eq!(ok("100 / 5 / 2"), 10);
        assert_eq!(ok("2 - 3 + 4"), 3);
    }

    #[test]
    fn parentheses_override_precedence() {
        assert_eq!(ok("(3 + 4) * 2"), 14);
        assert_eq!(ok("((1 + 2) * (3 + 4))"), 21);
        assert_eq!(ok("2 * (3 * (4 + 1))"), 30);
    }

    #[test]
    fn unary_minus_nests_and_binds_tighter_than_multiply() {
        assert_eq!(ok("-3 + 5"), 2);
        assert_eq!(ok("--3"), 3);
        assert_eq!(ok("-2 * 3"), -6, "unary minus binds tighter than '*'");
        assert_eq!(ok("-(2 + 3)"), -5);
        assert_eq!(ok("3 - -2"), 5);
    }

    #[test]
    fn whitespace_is_optional_everywhere() {
        assert_eq!(ok("1+2"), 3);
        assert_eq!(ok("  1 + 2  "), 3);
        assert_eq!(ok("(1 +\t2)\n* 3"), 9);
    }

    #[test]
    fn division_truncates_toward_zero() {
        assert_eq!(ok("7 / 2"), 3);
        assert_eq!(ok("-7 / 2"), -3, "truncation, not floor");
        assert_eq!(ok("8 / 2"), 4);
    }

    #[test]
    fn arithmetic_is_checked_not_wrapping() {
        assert_eq!(ok("9223372036854775807"), i64::MAX);
        assert!(matches!(
            evaluate("9223372036854775807 + 1"),
            Err(EvalError::Overflow { operation: "+", .. })
        ));
        assert!(matches!(
            evaluate("3037000500 * 3037000500"),
            Err(EvalError::Overflow { operation: "*", .. })
        ));
        // The digit run itself is rejected before any operator is applied.
        assert_eq!(
            evaluate("9223372036854775808"),
            Err(EvalError::NumberTooLarge { offset: 0 })
        );
    }

    #[test]
    fn errors_carry_the_offset_of_the_offender() {
        assert_eq!(
            evaluate("3 $ 4"),
            Err(EvalError::UnexpectedChar { ch: '$', offset: 2 })
        );
        assert_eq!(evaluate("1 / 0"), Err(EvalError::DivisionByZero { offset: 2 }));
        assert_eq!(evaluate("3 +"), Err(EvalError::UnexpectedEnd));
        assert_eq!(evaluate("(1 + 2"), Err(EvalError::UnclosedParen { offset: 0 }));
        assert_eq!(evaluate("(1 2)"), Err(EvalError::ExpectedClose { offset: 3 }));
        assert_eq!(evaluate("1 2"), Err(EvalError::TrailingToken { offset: 2 }));
        assert_eq!(evaluate("* 3"), Err(EvalError::UnexpectedToken { offset: 0 }));
        assert_eq!(evaluate(""), Err(EvalError::UnexpectedEnd));
        assert_eq!(evaluate("   "), Err(EvalError::UnexpectedEnd));
    }

    #[test]
    fn errors_display_with_a_position_and_are_std_errors() {
        let error = evaluate("1 / 0").unwrap_err();
        assert_eq!(error.to_string(), "division by zero at byte 2");

        let boxed: Box<dyn std::error::Error> = Box::new(error);
        assert!(boxed.to_string().contains("byte 2"), "{boxed}");
    }

    #[test]
    fn a_table_of_expressions_matches_hand_evaluation() {
        let cases = [
            ("1", 1),
            ("1 + 1", 2),
            ("2 * 3 + 4 * 5", 26),
            ("(1 + 1) * (1 + 1)", 4),
            ("100 - 10 * 5", 50),
            ("3 * (4 - 1)", 9),
            ("2 * 2 * 2 * 2", 16),
            ("0 * 1234", 0),
        ];
        for (input, expected) in cases {
            assert_eq!(ok(input), expected, "input = {input}");
        }
    }
}
