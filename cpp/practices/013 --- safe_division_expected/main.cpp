/// @file
/// Failure as a value: `std::expected<int, DivError>` instead of an exception, a sentinel, or
/// an out-parameter.
///
/// What this item pins down:
///
/// * **`std::expected` is not `std::optional`.** The failure case carries *why*, so the caller
///   can distinguish "divide by zero" from "overflow" and act differently.
/// * **Errors compose without `if`s.** `and_then` short-circuits the chain on the first
///   failure; `transform` maps the success value and leaves the error untouched. The
///   arithmetic below is a pipeline, not a ladder of early returns.
/// * **No sentinel values.** `0` is a legal quotient, so "return `-1` on error" is a contract
///   bug waiting to happen -- this API makes the error unrepresentable as a quotient.
/// * **Checked arithmetic, like the Rust items.** `INT_MIN / -1` is UB in C++ (it overflows),
///   so the overflow is detected *before* the division, not diagnosed by a sanitizer later.

#include <climits>
#include <cstdio>
#include <expected>
#include <string_view>

namespace ladder {

/// Why a division could not be performed.
enum class DivError {
    DivideByZero,
    Overflow,
};

/// A human-readable reason, for logs and error messages.
[[nodiscard]] constexpr std::string_view describe(DivError error) noexcept {
    switch (error) {
        case DivError::DivideByZero:
            return "division by zero";
        case DivError::Overflow:
            return "integer overflow (INT_MIN / -1)";
    }
    return "unknown error";
}

/// Integer division that reports both ways it can fail.
[[nodiscard]] constexpr std::expected<int, DivError> divide(int numerator,
                                                           int denominator) noexcept {
    if (denominator == 0) {
        return std::unexpected(DivError::DivideByZero);
    }
    // why checked before dividing: INT_MIN / -1 is undefined behaviour in C++, not a trap that
    // a sanitizer will readably explain. The only overflowing quotient is this one pair.
    if (numerator == INT_MIN && denominator == -1) {
        return std::unexpected(DivError::Overflow);
    }
    return numerator / denominator;
}

/// Multiplication with the same error type, so it can be chained after `divide`.
///
/// why a compiler builtin: the sign combinations of manual overflow checks are exactly the
/// place where hand-written conditions get one branch wrong. `__builtin_mul_overflow` is the
/// checked multiply the platform already has.
[[nodiscard]] std::expected<int, DivError> multiply(int left, int right) noexcept {
#if defined(__GNUC__) || defined(__clang__)
    int product = 0;
    if (__builtin_mul_overflow(left, right, &product)) {
        return std::unexpected(DivError::Overflow);
    }
    return product;
#else
    const long long wide = static_cast<long long>(left) * static_cast<long long>(right);
    if (wide > INT_MAX || wide < INT_MIN) {
        return std::unexpected(DivError::Overflow);
    }
    return static_cast<int>(wide);
#endif
}

/// `(numerator / denominator) * factor`, with no error handling at this level.
///
/// why `and_then`: the lambda only runs when `divide` succeeded, so it does not need to
/// inspect the error -- the first failure short-circuits the whole pipeline.
[[nodiscard]] std::expected<int, DivError> scale_quotient(int numerator, int denominator,
                                                          int factor) {
    return divide(numerator, denominator).and_then(
        [factor](int quotient) { return multiply(quotient, factor); });
}

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the suite.
void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

// The return type is a value: copyable, cheap to move, and comparable.
static_assert(std::is_copy_constructible_v<std::expected<int, ladder::DivError>>);
static_assert(std::is_nothrow_move_constructible_v<std::expected<int, ladder::DivError>>);
static_assert(sizeof(std::expected<int, ladder::DivError>) <= 2 * sizeof(int));
static_assert(noexcept(ladder::divide(1, 1)));

void test_success_carries_the_quotient() {
    const auto result = ladder::divide(7, 2);
    check(result.has_value(), "7 / 2 succeeds");
    check_eq(*result, 3, "integer division truncates toward zero");
    check_eq(result.value(), 3, "value() agrees with operator*");
    check_eq(ladder::divide(-7, 2).value(), -3, "-7 / 2 is -3, not -4");
    check_eq(ladder::divide(0, 5).value(), 0, "zero is a legal quotient, not a sentinel");
}

void test_division_by_zero_is_an_error_value() {
    const auto result = ladder::divide(1, 0);
    check(!result.has_value(), "1 / 0 must not produce a value");
    check_eq(result.error(), ladder::DivError::DivideByZero, "the error says why");
    check_eq(ladder::divide(0, 0).error(), ladder::DivError::DivideByZero,
             "0 / 0 is also a division by zero");
}

void test_int_min_divided_by_minus_one_overflows() {
    const auto result = ladder::divide(INT_MIN, -1);
    check(!result.has_value(), "INT_MIN / -1 is not representable");
    check_eq(result.error(), ladder::DivError::Overflow, "reported as overflow, not UB");
    check_eq(ladder::divide(INT_MIN, 1).value(), INT_MIN, "INT_MIN / 1 is fine");
}

void test_the_pipeline_short_circuits_on_the_first_error() {
    // 6 / 3 = 2, then 2 * 4 = 8.
    check_eq(ladder::scale_quotient(6, 3, 4).value(), 8, "the happy path composes");

    // The division fails, so `multiply` must never run; its error would be different.
    const auto failed = ladder::scale_quotient(1, 0, 4);
    check(!failed.has_value(), "the chain fails");
    check_eq(failed.error(), ladder::DivError::DivideByZero,
             "the *first* error survives, the second step never ran");

    // The division succeeds and the multiply overflows: the second error is the one reported.
    const auto overflowed = ladder::scale_quotient(1000, 1, 3'000'000);
    check_eq(overflowed.error(), ladder::DivError::Overflow, "the second step's error surfaces");
}

void test_transform_maps_values_and_passes_errors_through() {
    const auto doubled = ladder::divide(9, 3).transform([](int quotient) { return quotient * 2; });
    check_eq(doubled.value(), 6, "transform runs on success");

    const auto failed = ladder::divide(9, 0).transform([](int quotient) { return quotient * 2; });
    check(!failed.has_value(), "transform does not resurrect an error");
    check_eq(failed.error(), ladder::DivError::DivideByZero, "the error is unchanged");
}

void test_defaults_and_comparison_are_available() {
    check_eq(ladder::divide(1, 0).value_or(-1), -1, "value_or supplies the fallback");
    check_eq(ladder::divide(8, 2).value_or(-1), 4, "value_or is ignored on success");
    check(ladder::divide(8, 2) == std::expected<int, ladder::DivError>{4},
          "expected compares by value, so tests can use ==");
}

void test_describe_explains_every_error() {
    check_eq(ladder::describe(ladder::DivError::DivideByZero), std::string_view("division by zero"),
             "the zero case is described");
    check_eq(ladder::describe(ladder::DivError::Overflow),
             std::string_view("integer overflow (INT_MIN / -1)"), "the overflow case is described");
}

int run_tests() {
    test_success_carries_the_quotient();
    test_division_by_zero_is_an_error_value();
    test_int_min_divided_by_minus_one_overflows();
    test_the_pipeline_short_circuits_on_the_first_error();
    test_transform_maps_values_and_passes_errors_through();
    test_defaults_and_comparison_are_available();
    test_describe_explains_every_error();
    return failures == 0 ? 0 : 1;
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();

    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    for (const auto& [numerator, denominator] : {std::pair{7, 2}, std::pair{1, 0},
                                                std::pair{INT_MIN, -1}}) {
        const auto result = ladder::divide(numerator, denominator);
        if (result) {
            std::printf("%d / %d = %d\n", numerator, denominator, *result);
        } else {
            std::printf("%d / %d failed: %.*s\n", numerator, denominator,
                        static_cast<int>(ladder::describe(result.error()).size()),
                        ladder::describe(result.error()).data());
        }
    }
    return status;
}
