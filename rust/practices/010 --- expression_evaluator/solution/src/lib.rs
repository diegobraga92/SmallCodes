//! A recursive-descent evaluator for integer arithmetic with the usual
//! precedence: `*` and `/` bind tighter than `+` and `-`, parentheses regroup,
//! and unary minus is allowed. The grammar reads top-down:
//!
//! ```text
//! expr    := term (('+' | '-') term)*
//! term    := factor (('*' | '/') factor)*
//! factor  := ('+' | '-')? primary
//! primary := number | '(' expr ')'
//! ```

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(i64),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '0'..='9' => {
                let mut value = 0i64;
                while let Some(&d) = chars.peek() {
                    if let Some(digit) = d.to_digit(10) {
                        value = value * 10 + digit as i64;
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Number(value));
            }
            '+' => {
                chars.next();
                tokens.push(Token::Plus);
            }
            '-' => {
                chars.next();
                tokens.push(Token::Minus);
            }
            '*' => {
                chars.next();
                tokens.push(Token::Star);
            }
            '/' => {
                chars.next();
                tokens.push(Token::Slash);
            }
            '(' => {
                chars.next();
                tokens.push(Token::LParen);
            }
            ')' => {
                chars.next();
                tokens.push(Token::RParen);
            }
            other => return Err(format!("unexpected character {other:?}")),
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn expr(&mut self) -> Result<i64, String> {
        let mut value = self.term()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Token::Plus | Token::Minus => {
                    self.advance();
                    let rhs = self.term()?;
                    value = if op == Token::Plus { value + rhs } else { value - rhs };
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn term(&mut self) -> Result<i64, String> {
        let mut value = self.factor()?;
        while let Some(op) = self.peek().cloned() {
            match op {
                Token::Star | Token::Slash => {
                    self.advance();
                    let rhs = self.factor()?;
                    value = if op == Token::Star {
                        value * rhs
                    } else {
                        if rhs == 0 {
                            return Err("division by zero".to_string());
                        }
                        value / rhs
                    };
                }
                _ => break,
            }
        }
        Ok(value)
    }

    fn factor(&mut self) -> Result<i64, String> {
        match self.peek().cloned() {
            Some(Token::Minus) => {
                self.advance();
                Ok(-self.factor()?)
            }
            Some(Token::Plus) => {
                self.advance();
                self.factor()
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<i64, String> {
        match self.advance() {
            Some(Token::Number(n)) => Ok(n),
            Some(Token::LParen) => {
                let value = self.expr()?;
                match self.advance() {
                    Some(Token::RParen) => Ok(value),
                    _ => Err("expected ')'".to_string()),
                }
            }
            other => Err(format!("unexpected token {other:?}")),
        }
    }
}

/// Evaluate an integer expression. `3 + 4 * 2` yields `11`, not `14`.
pub fn eval(input: &str) -> Result<i64, String> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err("empty expression".to_string());
    }
    let mut parser = Parser { tokens, pos: 0 };
    let value = parser.expr()?;
    if parser.pos != parser.tokens.len() {
        return Err("trailing tokens".to_string());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_precedence() {
        assert_eq!(eval("3 + 4 * 2").unwrap(), 11);
        assert_eq!(eval("3 * 4 + 2").unwrap(), 14);
        assert_eq!(eval("2 + 3 * 4 - 5").unwrap(), 9);
    }

    #[test]
    fn parentheses_regroup() {
        assert_eq!(eval("(3 + 4) * 2").unwrap(), 14);
        assert_eq!(eval("2 * (3 + (4 - 1))").unwrap(), 12);
    }

    #[test]
    fn unary_minus_and_whitespace() {
        assert_eq!(eval("-5 + 10").unwrap(), 5);
        assert_eq!(eval("  7  -   -3 ").unwrap(), 10);
        assert_eq!(eval("-(2 * 3)").unwrap(), -6);
    }

    #[test]
    fn integer_division() {
        assert_eq!(eval("7 / 2").unwrap(), 3);
        assert_eq!(eval("100 / 5 / 2").unwrap(), 10);
    }

    #[test]
    fn errors_are_reported() {
        assert!(eval("1 / 0").unwrap_err().contains("division by zero"));
        assert!(eval("(1 + 2").is_err());
        assert!(eval("").is_err());
        assert!(eval("1 2").is_err());
        assert!(eval("1 $ 2").is_err());
    }
}
