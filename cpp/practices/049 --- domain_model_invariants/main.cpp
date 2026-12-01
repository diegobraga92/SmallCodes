/// @file
/// A domain model whose invariants cannot be broken from the outside: a `BankAccount` that cannot go
/// negative, cannot be constructed in an invalid state, and whose id cannot change.
///
/// * **The constructor is private and a factory returns `std::expected`.** An invariant checked in a
///   constructor has only two outcomes: throw, or exist in a broken state. `open()` returns
///   `std::expected<Account, AccountError>`, so "an account with a negative opening balance" is a value the
///   caller must handle rather than an exception that must be caught -- and no `Account` object ever exists
///   with a balance it should not have.
/// * **An operation returns a result, not a flag and a log line.** `withdraw` returns
///   `std::expected<void, AccountError>`: success or a reason. The balance is untouched on failure, which is
///   what makes the "insufficient funds" case atomic rather than "we tried and then rolled back by hand".
/// * **Money is integer cents, never `double`.** `0.1 + 0.2 != 0.3` in binary floating point, and a ledger
///   with that property loses a cent per ten thousand operations and fails an audit years later. `Money`
///   holds `int64_t` cents, so the arithmetic is exact and the rounding decision is explicit at the boundary
///   where somebody converts user input.
/// * **The id is its own type, and it is immutable.** `AccountId` cannot be built from an `int` implicitly and
///   is a `const` member of the account, so assignment cannot re-label an account. A bare `std::uint64_t`
///   invites `deposit(other_account.id())`, which the strong type turns into a compile error.
/// * **`close()` requires a zero balance.** Deactivating an account with money in it is a data-loss bug that
///   looks like a tidy shutdown -- the same shape as item 037's "close means no new items", and the same
///   answer: refuse the transition instead of silently discarding the value.
/// * **A closed account refuses deposits and withdrawals, but stays readable.** `balance()` and `id()` remain
///   valid, because a ledger entry has to be able to report history; only state-*changing* operations are
///   refused. That asymmetry is the difference between a closed account and a deleted one.
/// * **The invariant is a method, so it can be checked anywhere.** `invariants_hold()` is not a comment: the
///   randomised test calls it after every operation, which turns "the balance is never negative" from a claim
///   about the code you read into a claim about the code that ran.
/// * **Value semantics where they belong, identity where it matters.** `Money` and `AccountId` are regular
///   value types with `operator<=>`; `Account` is not assignable (its id is `const`), because assigning over
///   an account is never what a domain means.

#include <compare>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <expected>
#include <string>
#include <string_view>

namespace ladder {

enum class AccountError { negative_amount, insufficient_funds, account_closed, non_zero_balance };

[[nodiscard]] constexpr std::string_view to_string(AccountError error) noexcept {
    switch (error) {
        case AccountError::negative_amount:
            return "the amount must be positive";
        case AccountError::insufficient_funds:
            return "insufficient funds";
        case AccountError::account_closed:
            return "the account is closed";
        case AccountError::non_zero_balance:
            return "the balance must be zero before closing";
    }
    return "unknown";
}

/// Exact money: integer cents. The type exists so that no `double` can reach the ledger by accident.
class Money {
public:
    constexpr Money() = default;
    [[nodiscard]] static constexpr Money from_cents(std::int64_t cents) noexcept { return Money{cents}; }

    [[nodiscard]] constexpr std::int64_t cents() const noexcept { return cents_; }
    [[nodiscard]] constexpr bool is_positive() const noexcept { return cents_ > 0; }

    friend constexpr Money operator+(Money lhs, Money rhs) noexcept {
        return Money{lhs.cents_ + rhs.cents_};
    }
    friend constexpr Money operator-(Money lhs, Money rhs) noexcept {
        return Money{lhs.cents_ - rhs.cents_};
    }
    friend constexpr auto operator<=>(Money, Money) noexcept = default;

    /// "12.34" / "-0.05", with the sign on the whole amount rather than on the cents.
    [[nodiscard]] std::string to_string() const {
        const std::int64_t magnitude = cents_ < 0 ? -cents_ : cents_;
        char buffer[32];
        const int written = std::snprintf(buffer, sizeof buffer, "%s%lld.%02lld",
                                          cents_ < 0 ? "-" : "", static_cast<long long>(magnitude / 100),
                                          static_cast<long long>(magnitude % 100));
        return std::string{buffer, static_cast<std::size_t>(written)};
    }

private:
    explicit constexpr Money(std::int64_t cents) noexcept : cents_(cents) {}
    std::int64_t cents_ = 0;
};

/// A strong id: explicit construction, value semantics, and no conversion to or from `int`.
class AccountId {
public:
    explicit constexpr AccountId(std::uint64_t value) noexcept : value_(value) {}
    [[nodiscard]] constexpr std::uint64_t value() const noexcept { return value_; }
    friend constexpr auto operator<=>(AccountId, AccountId) noexcept = default;

private:
    std::uint64_t value_;
};

class Account {
public:
    /// The only way to make one, and it can fail. `initial` must not be negative.
    [[nodiscard]] static std::expected<Account, AccountError> open(AccountId id, Money initial) {
        if (initial.cents() < 0) return std::unexpected(AccountError::negative_amount);
        return Account{id, initial};
    }

    /// A closed account refuses everything that would change it.
    [[nodiscard]] std::expected<void, AccountError> deposit(Money amount) {
        if (!open_) return std::unexpected(AccountError::account_closed);
        if (!amount.is_positive()) return std::unexpected(AccountError::negative_amount);
        balance_ = balance_ + amount;
        return {};
    }

    /// All-or-nothing: on `insufficient_funds` the balance is exactly what it was.
    [[nodiscard]] std::expected<void, AccountError> withdraw(Money amount) {
        if (!open_) return std::unexpected(AccountError::account_closed);
        if (!amount.is_positive()) return std::unexpected(AccountError::negative_amount);
        if (amount > balance_) return std::unexpected(AccountError::insufficient_funds);
        balance_ = balance_ - amount;
        return {};
    }

    /// Closing is a transition with a precondition, not a flag the caller sets.
    [[nodiscard]] std::expected<void, AccountError> close() {
        if (!open_) return std::unexpected(AccountError::account_closed);
        if (balance_.cents() != 0) return std::unexpected(AccountError::non_zero_balance);
        open_ = false;
        return {};
    }

    [[nodiscard]] AccountId id() const noexcept { return id_; }
    [[nodiscard]] Money balance() const noexcept { return balance_; }
    [[nodiscard]] bool is_open() const noexcept { return open_; }

    /// The invariant, executable: a balance that can never be negative, enforced at every entry point.
    [[nodiscard]] bool invariants_hold() const noexcept { return balance_.cents() >= 0; }

private:
    Account(AccountId id, Money initial) noexcept : id_(id), balance_(initial) {}

    const AccountId id_;  // const: no assignment can re-label an account
    Money balance_;
    bool open_ = true;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::Account;
using ladder::AccountError;
using ladder::AccountId;
using ladder::Money;
using ladder::to_string;

int failures = 0;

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

[[nodiscard]] Money yuan(std::int64_t cents) { return Money::from_cents(cents); }

void test_an_account_cannot_be_opened_with_a_negative_balance() {
    const auto attempt = Account::open(AccountId{1}, yuan(-1));
    check(!attempt.has_value(), "opening with a negative balance fails");
    check_eq(attempt.error(), AccountError::negative_amount, "and names the reason");
    check_eq(std::string{to_string(attempt.error())}, std::string{"the amount must be positive"},
             "with a message a caller can show");
}

void test_a_failed_withdrawal_leaves_the_balance_untouched() {
    auto opened = Account::open(AccountId{2}, yuan(500));
    check(opened.has_value(), "a valid account opens");
    Account& account = *opened;

    const auto attempt = account.withdraw(yuan(5000));
    check(!attempt.has_value(), "withdrawing more than the balance fails");
    check_eq(attempt.error(), AccountError::insufficient_funds, "with insufficient_funds");
    check_eq(account.balance(), yuan(500), "and the balance is exactly what it was");
    check(account.invariants_hold(), "so the invariant still holds");

    check(account.withdraw(yuan(500)).has_value(), "withdrawing exactly the balance succeeds");
    check_eq(account.balance(), yuan(0), "leaving zero, which is legal");
}

void test_zero_and_negative_amounts_are_refused() {
    auto opened = Account::open(AccountId{3}, yuan(1000));
    check(opened.has_value(), "the account opens");
    Account& account = *opened;

    check(!account.deposit(yuan(0)).has_value(), "a zero deposit is refused");
    check(!account.deposit(yuan(-100)).has_value(), "and so is a negative one");
    check(!account.withdraw(yuan(0)).has_value(), "a zero withdrawal is refused");
    check(!account.withdraw(yuan(-100)).has_value(), "and so is a negative one");
    check_eq(account.balance(), yuan(1000), "the balance never moved");

    // A negative "withdrawal" would be a deposit through the back door; the guard is the reason it is not.
    check_eq(account.deposit(yuan(1)).has_value(), true, "an ordinary deposit still works");
    check_eq(account.balance(), yuan(1001), "and is added once");
}

void test_closing_requires_a_zero_balance() {
    auto opened = Account::open(AccountId{4}, yuan(250));
    check(opened.has_value(), "the account opens");
    Account& account = *opened;

    check(!account.close().has_value(), "closing with money in it is refused");
    check_eq(account.is_open(), true, "so the account is still open");
    check(account.withdraw(yuan(250)).has_value(), "the money can be taken out");
    check(account.close().has_value(), "and then the account closes");

    check(!account.close().has_value(), "closing twice is refused");
    check(!account.deposit(yuan(1)).has_value(), "a closed account refuses deposits");
    check(!account.withdraw(yuan(1)).has_value(), "and withdrawals");
    check_eq(account.balance(), yuan(0), "while its balance stays readable");
    check_eq(account.id(), AccountId{4}, "and so does its id");
}

void test_money_arithmetic_is_exact_where_double_is_not() {
    // Ten deposits of ten cents is one yuan, exactly, because the type has no fractional part to lose.
    Money total = yuan(0);
    for (int i = 0; i < 10; ++i) total = total + yuan(10);
    check_eq(total, yuan(100), "ten times ten cents is one yuan");
    check_eq(total.to_string(), std::string{"1.00"}, "and it prints as one yuan");

    // The same ten additions in `double`, which is what a `double`-based ledger would have done.
    double naive = 0.0;
    for (int i = 0; i < 10; ++i) naive += 0.1;
    check(naive != 1.0, "the double version is not 1.0: this is the bug integer cents prevents");

    check_eq(yuan(-5).to_string(), std::string{"-0.05"}, "a negative amount prints with one sign");
    check_eq(yuan(1234).to_string(), std::string{"12.34"}, "and the cents are two digits");
}

void test_a_random_operation_sequence_never_breaks_the_invariant() {
    auto opened = Account::open(AccountId{5}, yuan(100));
    check(opened.has_value(), "the account opens with one yuan");
    Account& account = *opened;

    // A seeded LCG, not <random>: the sequence below is the same on every run, so a failure reproduces.
    std::uint32_t state = 12345u;
    const auto next = [&state] {
        state = state * 1664525u + 1013904223u;
        return state;
    };

    std::int64_t expected = 100;
    for (int step = 0; step < 500; ++step) {
        const auto amount = yuan(1 + static_cast<std::int64_t>(next() % 60));
        if (next() % 2 == 0) {
            if (account.deposit(amount).has_value()) expected += amount.cents();
        } else {
            const auto result = account.withdraw(amount);
            if (result.has_value()) {
                expected -= amount.cents();
            } else {
                check_eq(result.error(), AccountError::insufficient_funds,
                         "the only possible refusal here is insufficient funds");
            }
        }
        check(account.invariants_hold(), "the invariant holds after every single operation");
        if (!account.invariants_hold()) return;  // one report is enough
    }
    check_eq(account.balance(), yuan(expected), "and the balance equals the ledger of accepted operations");
    check(account.balance().cents() >= 0, "a balance that only ever moves by accepted operations is non-negative");
}

int run_tests() {
    test_an_account_cannot_be_opened_with_a_negative_balance();
    test_a_failed_withdrawal_leaves_the_balance_untouched();
    test_zero_and_negative_amounts_are_refused();
    test_closing_requires_a_zero_balance();
    test_money_arithmetic_is_exact_where_double_is_not();
    test_a_random_operation_sequence_never_breaks_the_invariant();
    return failures == 0 ? 0 : 1;
}

/// The demo is a ledger: every operation, its verdict, and the balance afterwards.
void demo() {
    auto opened = Account::open(AccountId{7}, yuan(1000));
    if (!opened) {
        std::printf("  the account could not be opened: %s\n",
                    std::string{to_string(opened.error())}.c_str());
        return;
    }
    Account& account = *opened;

    std::printf("-- account %llu opened with %s --\n",
                static_cast<unsigned long long>(account.id().value()), account.balance().to_string().c_str());
    std::printf("  %-22s %-36s %s\n", "operation", "verdict", "balance");

    const auto report = [&account](std::string_view operation, std::expected<void, AccountError> result) {
        const std::string verdict = result ? std::string{"ok"} : std::string{to_string(result.error())};
        std::printf("  %-22.*s %-36s %s\n", static_cast<int>(operation.size()), operation.data(),
                    verdict.c_str(), account.balance().to_string().c_str());
    };

    report("deposit 12.50", account.deposit(yuan(1250)));
    report("withdraw 3.00", account.withdraw(yuan(300)));
    report("withdraw 99.00", account.withdraw(yuan(9900)));
    report("deposit 0.00", account.deposit(yuan(0)));
    report("withdraw -1.00", account.withdraw(yuan(-100)));
    report("close", account.close());
    report("withdraw 19.50", account.withdraw(yuan(1950)));
    report("close", account.close());
    report("deposit 1.00", account.deposit(yuan(100)));
    std::printf("  invariant still holds: %s\n", account.invariants_hold() ? "yes" : "no");
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }
    demo();
    return status;
}
