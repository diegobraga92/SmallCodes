# 040 · Domain model with invariants

A `BankAccount` that cannot go negative, cannot be built in an invalid state, and cannot be re-labelled.
Money is integer cents, the constructor is private, invalid transitions return a reason, and the invariant is
a method the randomised test calls after every one of 500 operations.

## Problem

- `Account::open(id, initial)` is the only way to construct an account and it returns
  `std::expected<Account, AccountError>`; a negative opening balance is an error value, not a half-built
  object.
- `deposit(amount)` and `withdraw(amount)` reject zero and negative amounts, refuse on a closed account, and
  `withdraw` refuses when the amount exceeds the balance — **without touching the balance**.
- `close()` requires a zero balance, and is refused a second time. After closing, state-changing operations are
  refused while `balance()` and `id()` keep answering, because a ledger entry must be able to report history.
- `Money` holds `int64_t` cents: `0.1 + 0.2` is exact, and `to_string()` prints `12.34`, `-0.05`, `1.00`.
- `AccountId` is a strong type: explicit construction, `operator<=>`, no implicit conversion to or from an
  integer, and a `const` member of the account.
- `invariants_hold()` is public, so tests (and asserts) can check the domain rule wherever they like.

## Interface

```cpp
enum class AccountError { negative_amount, insufficient_funds, account_closed, non_zero_balance };
[[nodiscard]] constexpr std::string_view to_string(AccountError) noexcept;

class Money {
public:
    constexpr Money() = default;
    [[nodiscard]] static constexpr Money from_cents(std::int64_t) noexcept;
    [[nodiscard]] constexpr std::int64_t cents() const noexcept;
    [[nodiscard]] constexpr bool is_positive() const noexcept;
    friend constexpr Money operator+(Money, Money) noexcept;
    friend constexpr Money operator-(Money, Money) noexcept;
    friend constexpr auto operator<=>(Money, Money) noexcept = default;
    [[nodiscard]] std::string to_string() const;
private:
    explicit constexpr Money(std::int64_t cents) noexcept;  // no accidental int -> Money
};

class AccountId {
public:
    explicit constexpr AccountId(std::uint64_t) noexcept;
    [[nodiscard]] constexpr std::uint64_t value() const noexcept;
    friend constexpr auto operator<=>(AccountId, AccountId) noexcept = default;
};

class Account {
public:
    [[nodiscard]] static std::expected<Account, AccountError> open(AccountId id, Money initial);
    [[nodiscard]] std::expected<void, AccountError> deposit(Money amount);
    [[nodiscard]] std::expected<void, AccountError> withdraw(Money amount);
    [[nodiscard]] std::expected<void, AccountError> close();
    [[nodiscard]] AccountId id() const noexcept;
    [[nodiscard]] Money balance() const noexcept;
    [[nodiscard]] bool is_open() const noexcept;
    [[nodiscard]] bool invariants_hold() const noexcept;
private:
    Account(AccountId id, Money initial) noexcept;   // private: the factory is the only door
    const AccountId id_;                             // const: no assignment can re-label it
    Money balance_;
    bool open_ = true;
};
```

## Why this design

1. **A private constructor plus a factory makes "invalid" unrepresentable.** If `Account` could be constructed
   directly, every caller would be responsible for the negative-balance check, and one of them would forget.
   `open()` returning `std::expected` moves that check to exactly one place and gives the caller a value to
   branch on instead of an exception to remember.
2. **Operations return reasons, not `bool`.** `std::expected<void, AccountError>` says *why* a withdrawal failed
   — insufficient funds, a closed account, or a nonsensical amount — which is the difference between a retry
   policy and a support ticket. A `bool` would collapse three causes into "no".
3. **Failure is atomic.** `withdraw` checks before it subtracts, so the balance after a refusal is bit-for-bit
   what it was. The alternative — subtract, notice, add back — is where negative balances come from when the
   restore path throws or returns early.
4. **Integer cents, because money is exact.** The test adds ten `0.1`s in `double` and asserts the result is
   *not* `1.0`, then does the same in `Money` and asserts it *is* exactly `100` cents. That failing `double` is
   the bug this type prevents, and it is measured rather than asserted in prose.
5. **A strong id removes a class of bug the compiler cannot otherwise see.** `AccountId` cannot be built from
   `7` implicitly, so `open(7, balance)` does not compile, and neither does passing an account's id where an
   amount is expected. A `using AccountId = std::uint64_t;` alias would accept both silently.
6. **`const AccountId id_` is the immutability, not a convention.** Assignment is gone (`const` member), which
   is correct for an entity: an account is not interchangeable with another account whose id you overwrite.
   Move-construction still works, so containers are fine.
7. **Closing is a guarded transition.** `close()` refuses while the balance is non-zero, because discarding
   money to make a state machine tidy is a data-loss bug. Item 024 makes the same argument about a queue's
   `close()`: "no new items" is not "discard the old ones".
8. **Readable after closing, mutable only while open.** The asymmetry is deliberate: history has to survive the
   transition, and only the operations that could break the invariant are refused. A deleted account cannot
   answer `balance()`, and a ledger that cannot report a closed account is not a ledger.

## Complexity

| operation | cost |
|---|---|
| `open` / `deposit` / `withdraw` / `close` | O(1): an integer compare and an integer add or subtract |
| `to_string` | O(1) — one `snprintf` into a 32-byte buffer |
| memory | 8 bytes of id, 8 bytes of balance, 1 byte of state, no allocation |
| the randomised test | 500 operations, each O(1), plus one invariant check — microseconds |

Wealth is not the constraint; arithmetic overflow is. `int64_t` cents covers about ±92 quadrillion, which is why
the type is `int64_t` rather than `int32_t` (±21 million yuan), and why `Money` has no `operator*`: a rate has
to be applied with an explicit rounding decision, in one place, by the caller who knows the currency's rules.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A public constructor taking a balance | one caller skips the check and an account exists with a negative balance | `test_an_account_cannot_be_opened_with_a_negative_balance` |
| Subtract-then-check in `withdraw` | a refused withdrawal still moves the balance, so the invariant is violated for a moment | `test_a_failed_withdrawal_leaves_the_balance_untouched` |
| Treating a negative amount as a reverse operation | `withdraw(-100)` becomes a deposit through the back door | `test_zero_and_negative_amounts_are_refused` |
| `double` for money | ten additions of `0.1` do not make `1.0`, and the ledger drifts | `test_money_arithmetic_is_exact_where_double_is_not` (the `double` loop is asserted to fail) |
| Closing with a non-zero balance | the money is discarded to make the state machine tidy | `test_closing_requires_a_zero_balance` (refused, then allowed after emptying) |
| A `bool` return instead of a reason | the caller cannot distinguish "closed" from "too poor" | `check_eq(attempt.error(), AccountError::insufficient_funds, …)` in the withdrawal test |
| A mutable id | `account = other` silently re-labels an account and its history | `const AccountId id_` — assignment does not compile |
| Deleting instead of closing | `balance()` cannot report a closed account, so the ledger has a hole | `test_closing_requires_a_zero_balance` (reads `balance()`/`id()` after closing) |

## Drills

**S09 · Classes, invariants and interfaces** (and **S10**, value categories at the boundary). The drill asks
for a class whose interface cannot express an invalid state; the exercise to do by hand is to try to break it.
Write, in a scratch file: a public constructor, a `set_balance(int64_t)` setter, an `int` id, and a `double`
balance — then write down which invariant each one loses and which test in this item would fail. That list is
the review checklist for any domain class.

**S10 also fixes the copy/move story.** Confirm by hand: `Account` is move-constructible but not
copy-assignable, because `id_` is `const`. Then explain why `std::vector<Account>` still works (move plus
`reserve`), and what `push_back` would need if `Account` were also not move-constructible.

## Provenance

No seed snippet: the manifest reserves `refreshers/16_classes.cpp` as the row's source, and that chapter is
where the rule comes from (*a class is a type with invariants; a struct is a bag of fields*). The code is
written for the ladder: the `expected`-returning factory, the refusal reasons, `Money` in integer cents with a
printing rule, the strong `AccountId`, the guarded `close()`, and the seeded 500-operation test that re-checks
the invariant after every step.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
