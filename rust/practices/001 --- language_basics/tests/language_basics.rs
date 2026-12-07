use language_basics::*;

#[test]
fn fizzbuzz_words() {
    assert_eq!(fizzbuzz_word(3), "Fizz");
    assert_eq!(fizzbuzz_word(5), "Buzz");
    assert_eq!(fizzbuzz_word(15), "FizzBuzz");
    assert_eq!(fizzbuzz_word(7), "");
    let seq = fizzbuzz(5);
    assert_eq!(seq, ["1", "2", "Fizz", "4", "Buzz"]);
}

#[test]
fn reverses_by_char_not_byte() {
    assert_eq!(reverse_chars("héllo"), "olléh");
    assert_eq!(reverse_chars(""), "");
}

#[test]
fn counts_vowels_case_insensitively() {
    assert_eq!(count_vowels("Hello World"), 3);
    assert_eq!(count_vowels("XYZ"), 0);
}

#[test]
fn max_value_handles_empty() {
    assert_eq!(max_value(&[3, -1, 9, 2]), Some(9));
    assert_eq!(max_value(&[]), None);
}

#[test]
fn palindrome_ignores_punctuation_and_case() {
    assert!(is_palindrome("A man, a plan, a canal: Panama"));
    assert!(!is_palindrome("not a palindrome"));
}

#[test]
fn primality() {
    assert!(!is_prime(0));
    assert!(!is_prime(1));
    assert!(is_prime(2));
    assert!(is_prime(97));
    assert!(!is_prime(100));
}

#[test]
fn fibonacci_iterative_matches_memoised() {
    for n in 0..20 {
        assert_eq!(fib(n), fib_memo(n), "n={n}");
    }
    assert_eq!(fib(10), Some(55));
}

#[test]
fn two_sum_single_pass() {
    assert_eq!(two_sum(&[2, 7, 11, 15], 9), Some((0, 1)));
    assert_eq!(two_sum(&[3, 2, 4], 6), Some((1, 2)));
    assert_eq!(two_sum(&[1, 2, 3], 100), None);
}
