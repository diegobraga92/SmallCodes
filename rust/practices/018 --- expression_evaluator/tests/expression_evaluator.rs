use expression_evaluator::eval;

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
