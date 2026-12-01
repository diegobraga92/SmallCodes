/// @file
/// SFINAE to concepts -- one API written twice, so the difference is measurable.
///
/// The seed (`examples/template_sfinae.cpp`) is three `enable_if` overloads of a single
/// `process` name: integral, floating point, and "anything non-arithmetic, assumed container-like".
/// That third arm is the weak one -- the negation of `is_arithmetic_v<T>` says nothing about
/// iteration, so the "container" overload is selected for a `struct Opaque {}` and then fails
/// *inside* the body, which is not SFINAE at all. This item keeps the same three-way shape and asks
/// the questions the drill asks, with both spellings of every constraint in the same translation
/// unit.
///
/// * **A concept is a named `bool`, not a new kind of type.** `Integral<T>` is a constant
///   expression; `template <Integral T>` is sugar for a constraint in a template parameter list,
///   plus an *ordering* that `enable_if` does not have. Everything a concept expresses, C++11 could
///   already express -- the difference is that the compiler now knows which spelling is stronger.
/// * **Subsumption is the one thing `enable_if` cannot do.** `IndexedContainer` is *defined as*
///   `SizedContainer<T> && requires(...)`, so the normal form contains both atomic constraints and
///   the compiler can prove it is the stronger one; `rank(vector)` then selects it unambiguously.
///   The `enable_if` equivalent -- two overloads distinguished only by a defaulted non-type
///   parameter whose conditions are nested -- is ambiguous, and the compiler's answer is recorded
///   verbatim below the overload set.
/// * **The concept spelling and the trait spelling must accept the same set of types.** That is the
///   item's contract, and it is checked by `static_assert` over a type list rather than by prose:
///   `NumericRange<T> == legacy::is_numeric_range<T>::value` for every `T` in the matrix, including
///   the three that fail (`std::vector<bool>`, `std::list<int>`, `int`).
/// * **A requirement that does not hold is `false`, not an error.** `PrivateIndex` has
///   `operator[]` behind `private:` and `DeletedSize` has a deleted `size()`; both are *rejected*
///   rather than diagnosed, because access and deletedness are checked in the immediate context.
///   This is exactly what makes SFINAE hard to read: silence is the failure mode.
/// * **`std::vector<bool>` is sized and indexed but not contiguous** -- it has no `data()`, so it
///   fails the `c.data()` requirement and therefore `NumericRange` too. `std::deque` fails the
///   same requirement (no `data()` either) while `std::list` never gets that far: it has `size()`
///   but no `operator[]`. Three different reasons, one `false`.
/// * **`std::string` *is* a `NumericRange`.** `char` is an integral type and `std::string` is
///   contiguous, so `scale("abc") == 98.0` is well-formed. Whether that is a bug or a feature is a
///   policy decision; the item pins the behaviour and names the one-line fix.
/// * **A constrained overload beats an unconstrained one, and that is a rule about
///   partial ordering**, not about bodies: `rank(42)` picks the unconstrained arm because the
///   others' constraints fail, `rank(list)` picks the `SizedContainer` arm, `rank(vector)` the
///   `IndexedContainer` arm. The three-arm chain is subsumption, not a chain of `if`s.
/// * **Where the constraint lives changes the diagnostic, not the semantics.** Both spellings
///   accept and reject the same types; only one of them says *which requirement* rejected the call.
///
/// The file also carries the W14 material: a hand-written `same_as_trait`, a `void_t` detector for
/// `.size()` whose answer is asserted equal to `SizedContainer<T>`, and one deliberately failing
/// `static_assert` left commented out with the compiler's message beside it.

#include <array>
#include <concepts>
#include <cstddef>
#include <cstdio>
#include <deque>
#include <list>
#include <map>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

// ---
// Type traits, the C++11 way (drill W14). Two of them are used as the "before" picture: they answer
// the same questions the concepts below answer, and the tests assert that the answers coincide.
// ---
template <class A, class B>
struct same_as_trait : std::false_type {};
template <class A>
struct same_as_trait<A, A> : std::true_type {};
template <class A, class B>
inline constexpr bool same_as_v = same_as_trait<A, B>::value;

/// `has_size_v<T>` is the detection idiom: `void_t` turns "this declaration is ill-formed" into
/// "this specialization does not exist", which is the whole trick behind every pre-C++20 trait.
template <class T, class = void>
struct has_size : std::false_type {};
template <class T>
struct has_size<T, std::void_t<decltype(std::declval<const T&>().size())>> : std::true_type {};
template <class T>
inline constexpr bool has_size_v = has_size<T>::value;

// ---
// The concepts (drill D07). Each `requires`-expression is a list of requirements, read top to
// bottom; the compound form `{ e } -> C` checks both that `e` is valid and that its type satisfies
// `C`.
// ---
template <class T>
concept Integral = std::is_integral_v<T>;

template <class T>
concept FloatingPoint = std::is_floating_point_v<T>;

/// A named disjunction. `Numeric<int>` is true because the `bool` is; nothing else is inherited.
template <class T>
concept Numeric = Integral<T> || FloatingPoint<T>;

template <class T>
concept SizedContainer = requires(const T& c) {
    { c.size() } -> std::convertible_to<std::size_t>;
};

/// Subsumption starts here: the definition *contains* `SizedContainer<T>`, so the compiler records
/// it as a stronger constraint rather than as an unrelated `bool`.
template <class T>
concept IndexedContainer = SizedContainer<T> && requires(const T& c) { c[std::size_t{0}]; };

/// `c.data()` has to exist *and* be a pointer: a `std::map`-like type could grow a `data()` member
/// returning something else, and this rejects it without a second concept.
template <class T>
concept ContiguousContainer = requires(const T& c) {
    { c.size() } -> std::convertible_to<std::size_t>;
    c.data();
    requires std::is_pointer_v<decltype(c.data())>;
};

/// A nested requirement at the end: it is evaluated only when everything before it holds, and a
/// failing nested requirement is a `false`, never a hard error.
template <class T>
concept NumericRange = ContiguousContainer<T> && requires {
    requires std::is_arithmetic_v<typename T::value_type>;
};

// ---
// The one piece of real work both spellings share, so the two overload sets cannot drift apart by
// accident: an empty range has mean 0.0 rather than a division by zero.
// ---
template <class C>
constexpr double mean_of(const C& c) {
    if (c.size() == 0) {
        return 0.0;
    }
    double total = 0.0;
    for (const auto& x : c) {
        total += static_cast<double>(x);
    }
    return total / static_cast<double>(c.size());
}

// ---
// The "before" spelling: constraints in the return type and in a defaulted non-type parameter.
// Three traits are needed to say what one concept says, and none of them can be compared with
// another for strength -- which is why the overload set below cannot rank its own arms.
// ---
namespace legacy {

template <class C, class = void>
struct is_sized : std::false_type {};
template <class C>
struct is_sized<C, std::void_t<decltype(std::declval<const C&>().size())>> : std::true_type {};

template <class C, class = void>
struct is_indexed : std::false_type {};
template <class C>
struct is_indexed<C, std::void_t<decltype(std::declval<const C&>()[std::size_t{0}])>>
    : std::true_type {};

/// Two expressions in one `void_t`: the second is only substituted if the first succeeded, so the
/// comma is doing the short-circuiting that `&&` does in a concept definition.
template <class C, class = void>
struct is_contiguous : std::false_type {};
template <class C>
struct is_contiguous<C, std::void_t<decltype(std::declval<const C&>().size()),
                                    decltype(std::declval<const C&>().data())>>
    : std::bool_constant<std::is_pointer_v<decltype(std::declval<const C&>().data())>> {};

/// `enable_if_t` in the specialization argument: if `is_contiguous` is false the specialization is
/// discarded instead of being instantiated with a missing `value_type`.
template <class C, class = void>
struct is_numeric_range : std::false_type {};
template <class C>
struct is_numeric_range<C, std::enable_if_t<is_contiguous<C>::value>>
    : std::bool_constant<std::is_arithmetic_v<typename C::value_type>> {};

template <class T>
constexpr std::enable_if_t<std::is_integral_v<T>, T> scale(T v) {
    return static_cast<T>(v * 2);
}

template <class T>
constexpr std::enable_if_t<std::is_floating_point_v<T>, T> scale(T v) {
    return v / 2;
}

/// The container arm the seed got wrong: it is conditioned on a *contiguity* trait, not on
/// `!is_arithmetic`, so a type that is neither arithmetic nor a range is rejected instead of
/// reaching a body that cannot compile.
template <class C, std::enable_if_t<is_numeric_range<C>::value, int> = 0>
constexpr double scale(const C& c) {
    return mean_of(c);
}

}  // namespace legacy

// ---
// The "after" spelling. Same three arms, same signature shape (`scale(const C&)`), no traits.
// ---
namespace modern {

template <Integral T>
constexpr T scale(T v) {
    return static_cast<T>(v * 2);
}

template <FloatingPoint T>
constexpr T scale(T v) {
    return v / 2;
}

template <NumericRange C>
constexpr double scale(const C& c) {
    return mean_of(c);
}

}  // namespace modern

// ---
// Partial ordering, which the legacy overload set cannot express. The three arms differ only in
// their constraints; `IndexedContainer` subsumes `SizedContainer`, which subsumes an empty
// constraint list, so the most specific viable arm wins with no ambiguity and no tag dispatch.
// ---
template <class T>
constexpr int rank(const T&) {
    return 0;
}

template <SizedContainer T>
constexpr int rank(const T&) {
    return 1;
}

template <IndexedContainer T>
constexpr int rank(const T&) {
    return 2;
}

}  // namespace ladder

// ---
// The same two-level ranking written the C++11 way, kept commented out because it does not compile:
// two candidates whose signatures differ only in a defaulted non-type parameter are
// indistinguishable, and `enable_if` gives the compiler no way to compare their conditions. The
// block was compiled in a namespace `trial` in a scratch copy, which is why the notes say
// `trial::rank_legacy`:
//
//     template <class C, std::enable_if_t<ladder::legacy::is_sized<C>::value, int> = 0>
//     constexpr int rank_legacy(const C&) { return 1; }
//
//     template <class C, std::enable_if_t<ladder::legacy::is_sized<C>::value &&
//                                         ladder::legacy::is_indexed<C>::value, int> = 0>
//     constexpr int rank_legacy(const C&) { return 2; }
//
//     rank_legacy(std::vector<int>{});
//
// GCC 15 -- `-std=c++23`:
//
//     error: call of overloaded 'rank_legacy(std::vector<int>)' is ambiguous
//     note: there are 2 candidates
//     note: candidate 1: 'constexpr int trial::rank_legacy(const C&) [with C = std::vector<int>;
//           typename std::enable_if<ladder::legacy::is_sized<C>::value, int>::type <anonymous> = 0]'
//     note: candidate 2: 'constexpr int trial::rank_legacy(const C&) [with C = std::vector<int>;
//           typename std::enable_if<(ladder::legacy::is_sized<C>::value &&
//           ladder::legacy::is_indexed<C>::value), int>::type <anonymous> = 0]'
//
// The two conditions are visibly nested *to a human*, and the notes print them side by side, so the
// message looks like it is about to pick candidate 2. It cannot: both defaulted parameters are of
// type `int`, so the two templates have identical parameter lists, and partial ordering is not
// allowed to look inside a `bool`. Constraints are compared in their *normal form* -- `A && B` is
// the set `{A, B}`, and `{A, B}` subsumes `{A}` because every atomic constraint of the weaker
// spelling also appears in the stronger one -- which is the entire mechanism that resolves the same
// call in the concepts version. `legacy::scale` above works only because no two of its arms are
// ever viable at once; `rank` breaks exactly that assumption.
// ---

namespace {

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

// ---
// The types that make the requirement lists interesting. Every one of them is a *negative* case
// except the standard containers, and each fails a different requirement -- that is the point of
// having four concepts instead of one.
// ---

/// Neither arithmetic nor a range: what the seed's `!std::is_arithmetic` arm accepts and then
/// rejects inside the body, which is a hard error rather than a substitution failure.
struct Opaque {
    int payload = 7;
};

/// `size()` and nothing else: satisfies `SizedContainer`, fails `IndexedContainer`, and the failure
/// is a `false` rather than an error.
struct SizeOnly {
    std::size_t size() const { return 3; }
};

/// `operator[]` exists but is private. Access is checked in the immediate context, so a
/// `requires`-expression reports the requirement as unsatisfied instead of diagnosing it.
struct PrivateIndex {
    std::size_t size() const { return 2; }

private:
    int operator[](std::size_t) const { return 0; }
};

/// `size()` is *deleted*. Naming a deleted function is also an immediate-context failure, so this
/// type is not sized -- a fact that surprises people who read "declared" as "callable".
struct DeletedSize {
    std::size_t size() const = delete;
};

/// `data()` exists and returns `int`. Without the `requires is_pointer_v<...>` line the concept
/// would accept this and the range-for in `mean_of` would then fail to compile.
struct NonPointerData {
    std::size_t size() const { return 1; }
    int data() const { return 0; }
};

/// A move constructor that is not `noexcept`: the W14 static_asserts need a negative case.
struct ThrowingMove {
    ThrowingMove() = default;
    ThrowingMove(ThrowingMove&&) {}
};

/// "Is this call well-formed?" asked the only way the standard allows to *fail*: with a dependent
/// expression. These two concepts are the test's probe into the overload sets, and they are the
/// reason the checks below compile at all.
template <class T>
concept ScalableByLegacy = requires(T v) { ladder::legacy::scale(v); };

template <class T>
concept ScalableByModern = requires(T v) { ladder::modern::scale(v); };

void test_integral_arm_doubles() {
    check_eq(ladder::legacy::scale(21), 42, "legacy: an int comes back doubled");
    check_eq(ladder::modern::scale(21), 42, "modern: an int comes back doubled");
    check_eq(ladder::modern::scale(21LL), 42LL, "the arm is generic over every integral type");
    check_eq(ladder::modern::scale(static_cast<unsigned short>(1000)),
             static_cast<unsigned short>(2000), "and keeps the argument's own type");
    check(std::is_same_v<decltype(ladder::modern::scale(21)), int>,
          "the return type of the integral arm is the deduced T");
}

void test_floating_arm_halves() {
    check_eq(ladder::legacy::scale(9.0), 4.5, "legacy: a double comes back halved");
    check_eq(ladder::modern::scale(9.0), 4.5, "modern: a double comes back halved");
    check_eq(ladder::modern::scale(9.0f), 4.5f, "float is its own deduced T");
    check(!ladder::Integral<double>, "a double is not integral");
    check(ladder::Numeric<double> && ladder::FloatingPoint<double>,
          "Numeric is the disjunction, not a separate classification");
}

void test_range_arm_returns_the_mean() {
    const std::vector<int> values{1, 2, 3};
    const std::array<double, 4> quarters{1.0, 2.0, 3.0, 4.0};

    check_eq(ladder::legacy::scale(values), 2.0, "legacy: the range arm returns the mean");
    check_eq(ladder::modern::scale(values), 2.0, "modern: same answer");
    check_eq(ladder::modern::scale(quarters), 2.5, "an array works through the same concept");
    check_eq(ladder::modern::scale(std::vector<int>{}), 0.0,
             "an empty range has mean 0.0, not a division by zero");
    check_eq(ladder::modern::scale(std::array<double, 0>{}), 0.0,
             "including a zero-length std::array");
}

void test_the_two_spellings_agree() {
    const std::vector<int> values{4, 8, 15, 16, 23, 42};
    const std::string word{"abc"};

    check_eq(ladder::legacy::scale(5), ladder::modern::scale(5), "int agrees");
    check_eq(ladder::legacy::scale(-5L), ladder::modern::scale(-5L), "long agrees");
    check_eq(ladder::legacy::scale(5.0), ladder::modern::scale(5.0), "double agrees");
    check_eq(ladder::legacy::scale(values), ladder::modern::scale(values), "vector<int> agrees");
    check_eq(ladder::legacy::scale(word), ladder::modern::scale(word), "std::string agrees");
}

/// The contract of the item: for every type in the matrix, the concept and the trait built from
/// `void_t` + `enable_if` give the same answer. The three `false`s are the interesting rows.
template <class T>
void check_range_spelling(std::string_view name) {
    check(ladder::NumericRange<T> == ladder::legacy::is_numeric_range<T>::value,
          std::string(name) + ": concept == trait");
}

void test_concept_and_trait_accept_the_same_types() {
    static_assert(ladder::NumericRange<std::vector<int>>);
    static_assert(ladder::NumericRange<std::array<double, 3>>);
    static_assert(ladder::NumericRange<std::string>);
    static_assert(!ladder::NumericRange<std::vector<bool>>);
    static_assert(!ladder::NumericRange<std::deque<int>>);
    static_assert(!ladder::NumericRange<std::list<int>>);
    static_assert(!ladder::NumericRange<std::map<int, int>>);
    static_assert(!ladder::NumericRange<int>);
    static_assert(!ladder::NumericRange<Opaque>);
    static_assert(!ladder::NumericRange<SizeOnly>);
    static_assert(!ladder::NumericRange<NonPointerData>);

    check_range_spelling<std::vector<int>>("vector<int>");
    check_range_spelling<std::array<double, 3>>("array<double,3>");
    check_range_spelling<std::string>("string");
    check_range_spelling<std::vector<bool>>("vector<bool>");
    check_range_spelling<std::deque<int>>("deque<int>");
    check_range_spelling<std::list<int>>("list<int>");
    check_range_spelling<std::map<int, int>>("map<int,int>");
    check_range_spelling<int>("int");
    check_range_spelling<Opaque>("Opaque");
    check_range_spelling<SizeOnly>("SizeOnly");
    check_range_spelling<NonPointerData>("NonPointerData");
}

/// W14's detection idiom next to the concept that replaces it. `has_size_v` is `true` for exactly
/// the types `SizedContainer` accepts -- including the two that are surprising: a private
/// `operator[]` does not matter here, but a deleted `size()` does.
void test_detection_trait_and_concept_agree() {
    static_assert(ladder::has_size_v<std::vector<int>>);
    static_assert(ladder::has_size_v<std::array<int, 3>>);
    static_assert(ladder::has_size_v<SizeOnly>);
    static_assert(ladder::has_size_v<PrivateIndex>);
    static_assert(!ladder::has_size_v<DeletedSize>);
    static_assert(!ladder::has_size_v<int>);
    static_assert(!ladder::has_size_v<Opaque>);

    static_assert(ladder::has_size_v<std::vector<int>> == ladder::SizedContainer<std::vector<int>>);
    static_assert(ladder::has_size_v<DeletedSize> == ladder::SizedContainer<DeletedSize>);
    static_assert(ladder::has_size_v<int> == ladder::SizedContainer<int>);

    check(ladder::has_size_v<std::vector<int>> == ladder::SizedContainer<std::vector<int>>,
          "vector<int>: detector == concept");
    check(ladder::has_size_v<PrivateIndex> == ladder::SizedContainer<PrivateIndex>,
          "PrivateIndex: detector == concept");
    check(ladder::has_size_v<DeletedSize> == ladder::SizedContainer<DeletedSize>,
          "DeletedSize: detector == concept");
    check(ladder::has_size_v<Opaque> == ladder::SizedContainer<Opaque>,
          "Opaque: detector == concept");
}

void test_requirements_fail_without_a_diagnostic() {
    check(ladder::SizedContainer<SizeOnly>, "size() alone satisfies SizedContainer");
    check(!ladder::IndexedContainer<SizeOnly>,
          "but not IndexedContainer -- and that is a false, not an error");
    check(ladder::SizedContainer<PrivateIndex>,
          "a public size() on the private-subscript type counts");
    check(!ladder::IndexedContainer<PrivateIndex>,
          "its private operator[] is not a capability: access is checked in the immediate context");
    check(!ladder::SizedContainer<DeletedSize>,
          "a deleted size() does not satisfy the requirement either");
    check(!ladder::ContiguousContainer<SizeOnly>, "SizeOnly has no data()");
    check(!ladder::ContiguousContainer<NonPointerData>,
          "data() returning int is rejected by the requires is_pointer_v<...> line");
    check(ladder::SizedContainer<NonPointerData>, "even though it is sized");

    // A `requires`-expression is the honest way to ask "is this call well-formed?", but it only
    // *swallows* the error while a template argument is being substituted. Written with a concrete
    // type -- `requires { ladder::legacy::scale(Opaque{}); }` -- the expression is dependent on
    // nothing, so GCC reports `no matching function for call to 'scale(Opaque)'` and the item does
    // not build. The two concepts above wrap the same call in a `T`, which is what makes it SFINAE.
    check(!ScalableByLegacy<Opaque>, "the legacy trait removes Opaque at overload resolution");
    check(!ScalableByModern<Opaque>, "and the concept removes it at constraint checking");
    check(ScalableByLegacy<std::vector<int>>, "while a vector is accepted by both");
    check(ScalableByModern<std::vector<int>>, "same for the concept");
    check(!ScalableByLegacy<SizeOnly> && !ScalableByModern<SizeOnly>,
          "SizeOnly is sized but not a numeric range, in both spellings");
    check(!ScalableByModern<std::list<int>>, "a list is never contiguous");
}

/// `vector<bool>` is the classic contiguous lie: sized, indexable, and backed by one bit per
/// element with proxy references. `ContiguousContainer` rejects it because there is no `data()`.
void test_vector_bool_is_not_contiguous() {
    static_assert(ladder::SizedContainer<std::vector<bool>>);
    static_assert(ladder::IndexedContainer<std::vector<bool>>);
    static_assert(!ladder::ContiguousContainer<std::vector<bool>>);
    static_assert(ladder::ContiguousContainer<std::vector<char>>);

    check(ladder::SizedContainer<std::vector<bool>>, "vector<bool> is sized");
    check(ladder::IndexedContainer<std::vector<bool>>, "and indexed");
    check(!ladder::ContiguousContainer<std::vector<bool>>,
          "but it has no data(): proxy references are not elements");
    check(!ladder::NumericRange<std::vector<bool>>, "so it is not a numeric range");
    check(!ladder::legacy::is_numeric_range<std::vector<bool>>::value, "the trait agrees");
    check(ladder::NumericRange<std::vector<char>>, "vector<char> does pass, one byte per element");
    check(ladder::NumericRange<std::deque<int>> == false, "a deque has no data() either");
}

/// The uncomfortable one: `char` is an integral type, so `std::string` is a contiguous range of
/// arithmetic values and the range arm accepts it. Pinned rather than hidden.
void test_string_is_a_numeric_range() {
    static_assert(ladder::NumericRange<std::string>);
    static_assert(ladder::Numeric<std::string::value_type>);

    check_eq(ladder::modern::scale(std::string("abc")), 98.0,
             "the mean of 'a','b','c' is 98.0 -- 97, 98, 99");
    check_eq(ladder::modern::scale(std::string{}), 0.0, "an empty string has mean 0");
    check(ladder::Numeric<char>, "because char satisfies Numeric");
    check(!ladder::Numeric<const char*>, "while a pointer to char does not");
}

/// Subsumption, observed from the outside: three overloads with the same signature and different
/// constraints, and the most specific one wins every call.
void test_subsumption_picks_the_most_constrained_arm() {
    check_eq(ladder::rank(42), 0, "int: only the unconstrained arm is viable");
    check_eq(ladder::rank(Opaque{}), 0, "Opaque: same");
    check_eq(ladder::rank(SizeOnly{}), 1, "SizeOnly: the SizedContainer arm wins");
    check_eq(ladder::rank(PrivateIndex{}), 1, "PrivateIndex: sized, not indexed");
    check_eq(ladder::rank(DeletedSize{}), 0, "DeletedSize: not sized at all");
    check_eq(ladder::rank(std::list<int>{3}), 1, "list: sized, no operator[]");
    check_eq(ladder::rank(std::map<int, int>{}), 1,
             "map: operator[] is non-const, so a const map is not indexable");
    check_eq(ladder::rank(std::deque<int>{1}), 2, "deque: sized and indexed");
    check_eq(ladder::rank(std::vector<int>{1}), 2, "vector: the IndexedContainer arm wins");
    check_eq(ladder::rank(std::string("ab")), 2, "string: also indexed");
}

/// W14: the assertions that belong at compile time rather than in a unit test. The runtime `check`
/// calls below are mirrors of the same facts, so a reader who only trusts `--selftest` sees them.
void test_compile_time_facts_are_asserted() {
    static_assert(ladder::same_as_v<int, int>);
    static_assert(!ladder::same_as_v<int, long>);
    static_assert(!ladder::same_as_v<int, const int>);
    static_assert(ladder::same_as_v<const int&, const int&>);

    static_assert(std::is_nothrow_move_constructible_v<std::vector<int>>);
    static_assert(std::is_nothrow_move_constructible_v<std::string>);
    static_assert(std::is_nothrow_move_constructible_v<std::array<int, 3>>);
    static_assert(!std::is_nothrow_move_constructible_v<ThrowingMove>);
    static_assert(std::is_trivially_copyable_v<std::array<int, 3>>);
    static_assert(!std::is_trivially_copyable_v<ThrowingMove>);

    check(ladder::same_as_v<int, int> == std::is_same_v<int, int>,
          "the hand-written same_as_trait agrees with std::is_same");
    check(ladder::same_as_v<int, long> == std::is_same_v<int, long>,
          "and on a mismatch too");
    check(std::is_nothrow_move_constructible_v<ThrowingMove> == false,
          "a user-provided move constructor is not noexcept by accident");
    check(std::is_trivially_copyable_v<std::array<int, 3>>,
          "std::array of int is trivially copyable");

    // Drill W14 asks for one intentionally failing assertion, left out of the build, with the
    // compiler's own text beside it. This is GCC 15's complete answer to
    //     static_assert(std::is_trivially_copyable_v<std::string>,
    //                   "std::string is trivially copyable");
    //
    //     error: static assertion failed: std::string is trivially copyable
    //
    // One line, no note, no type name: `static_assert` reports the message and the caret range and
    // stops, which is why the message has to carry the type. A concept failure, by contrast, prints
    // the failing requirement and the expression that made it false -- the pair quoted in the
    // README.
}

int run_tests() {
    test_integral_arm_doubles();
    test_floating_arm_halves();
    test_range_arm_returns_the_mean();
    test_the_two_spellings_agree();
    test_concept_and_trait_accept_the_same_types();
    test_detection_trait_and_concept_agree();
    test_requirements_fail_without_a_diagnostic();
    test_vector_bool_is_not_contiguous();
    test_string_is_a_numeric_range();
    test_subsumption_picks_the_most_constrained_arm();
    test_compile_time_facts_are_asserted();
    return failures == 0 ? 0 : 1;
}

/// One character per table cell: the demo is a capability matrix, because the answer to "why does
/// this overload not fire?" is almost always one of these seven columns being `-` where the reader
/// expected `y`.
const char* yn(bool value) {
    return value ? "y" : "-";
}

template <class T>
void print_row(const char* name) {
    std::printf("%-18s %-9s %-9s %-8s %-10s %-10s %-9s %s\n", name, yn(ladder::Integral<T>),
                yn(ladder::FloatingPoint<T>), yn(ladder::Numeric<T>),
                yn(ladder::SizedContainer<T>), yn(ladder::IndexedContainer<T>),
                yn(ladder::ContiguousContainer<T>), yn(ladder::NumericRange<T>));
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    std::printf("capability matrix (y = satisfies the concept, - = does not)\n");
    std::printf("%-18s %-9s %-9s %-8s %-10s %-10s %-9s %s\n", "type", "Integral", "Floating",
                "Numeric", "Sized", "Indexed", "Contiguous", "NumericRange");
    std::printf("%s\n", std::string(84, '-').c_str());
    print_row<int>("int");
    print_row<double>("double");
    print_row<char>("char");
    print_row<std::string>("std::string");
    print_row<std::vector<int>>("std::vector<int>");
    print_row<std::vector<char>>("std::vector<char>");
    print_row<std::vector<bool>>("std::vector<bool>");
    print_row<std::array<double, 3>>("array<double,3>");
    print_row<std::deque<int>>("std::deque<int>");
    print_row<std::list<int>>("std::list<int>");
    print_row<std::map<int, int>>("std::map<int,int>");
    print_row<SizeOnly>("SizeOnly");
    print_row<PrivateIndex>("PrivateIndex");
    print_row<DeletedSize>("DeletedSize");
    print_row<NonPointerData>("NonPointerData");
    print_row<Opaque>("Opaque");

    const std::vector<int> three{1, 2, 3};
    const std::string abc{"abc"};

    std::printf("\nsame three arms, two spellings\n");
    std::printf("  scale(21)             legacy=%-6g modern=%g\n",
                static_cast<double>(ladder::legacy::scale(21)),
                static_cast<double>(ladder::modern::scale(21)));
    std::printf("  scale(9.0)            legacy=%-6g modern=%g\n", ladder::legacy::scale(9.0),
                ladder::modern::scale(9.0));
    std::printf("  scale(vector{1,2,3})  legacy=%-6g modern=%g\n", ladder::legacy::scale(three),
                ladder::modern::scale(three));
    std::printf("  scale(string\"abc\")    legacy=%-6g modern=%g\n", ladder::legacy::scale(abc),
                ladder::modern::scale(abc));

    std::printf("\nsubsumption: one name, three constraints\n");
    std::printf("  rank(42)=%d  rank(list)=%d  rank(deque)=%d  rank(vector)=%d\n",
                ladder::rank(42), ladder::rank(std::list<int>{3}),
                ladder::rank(std::deque<int>{1}), ladder::rank(std::vector<int>{1}));

    std::printf("\nstatus: %s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
    return status;
}
