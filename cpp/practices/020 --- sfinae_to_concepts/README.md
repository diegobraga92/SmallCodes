# 020 — SFINAE to concepts

The seed (`cpp/examples/template_sfinae.cpp`, 46 lines) is one name with three `enable_if` arms:

```cpp
template <typename T>
typename std::enable_if<std::is_integral<T>::value, T>::type process(T value);       // ×2
template <typename T>
typename std::enable_if<std::is_floating_point<T>::value, T>::type process(T value); // ÷2
template <typename T>
typename std::enable_if<!std::is_arithmetic<T>::value, void>::type process(const T&); // prints
```

The third arm is the interesting one: `!is_arithmetic` is not a statement about iteration, so the
"container" overload is selected for *anything* that is not a number — a `struct Opaque {}`, a
`socket`, a `std::mutex` — and the failure happens inside the body, where SFINAE does not apply.
That is the bug the item starts from.

## Problem

Write three-arm `scale` twice, over the same three constraints, in one translation unit:

| argument | result |
|---|---|
| integral | `v * 2`, same type |
| floating point | `v / 2`, same type |
| contiguous numeric range | the mean as `double` |

and the same three constraints as *concepts*, so that "the concept accepts exactly what the trait
accepts" becomes a `static_assert` rather than a claim. Then add a deliberately over-constrained
`rank` — three overloads with identical signatures and nesting constraints — which is where
subsumption shows up as a testable behaviour instead of a footnote.

Input/output shape:

```
scale(21)                  -> 42        (int)
scale(9.0)                 -> 4.5       (double)
scale(vector{1,2,3})       -> 2.0       (mean)
scale("abc")               -> 98.0      (mean of the char codes; see below)
scale(Opaque{})            -> no viable overload, at the signature
rank(42)=0  rank(list)=1  rank(vector)=2
```

The item's contract is a 16-row capability matrix, printed by the demo and partly frozen by
`static_assert`:

```
type               Integral  Floating  Numeric  Sized      Indexed    Contiguous NumericRange
int                y         -         y        -          -          -         -
double             -         y         y        -          -          -         -
char               y         -         y        -          -          -         -
std::string        -         -         -        y          y          y         y
std::vector<int>   -         -         -        y          y          y         y
std::vector<char>  -         -         -        y          y          y         y
std::vector<bool>  -         -         -        y          y          -         -
array<double,3>    -         -         -        y          y          y         y
std::deque<int>    -         -         -        y          y          -         -
std::list<int>     -         -         -        y          -          -         -
std::map<int,int>  -         -         -        y          -          -         -
SizeOnly           -         -         -        y          -          -         -
PrivateIndex       -         -         -        y          -          -         -
DeletedSize        -         -         -        -          -          -         -
NonPointerData     -         -         -        y          -          -         -
Opaque             -         -         -        -          -          -         -
```

## Interface

```cpp
namespace ladder {

template <class T> concept Integral          = std::is_integral_v<T>;
template <class T> concept FloatingPoint     = std::is_floating_point_v<T>;
template <class T> concept Numeric           = Integral<T> || FloatingPoint<T>;

template <class T>
concept SizedContainer = requires(const T& c) {
    { c.size() } -> std::convertible_to<std::size_t>;
};

// subsumes SizedContainer: the definition contains it
template <class T>
concept IndexedContainer = SizedContainer<T> && requires(const T& c) { c[std::size_t{0}]; };

template <class T>
concept ContiguousContainer = requires(const T& c) {
    { c.size() } -> std::convertible_to<std::size_t>;
    c.data();
    requires std::is_pointer_v<decltype(c.data())>;   // exists *and* is a pointer
};

template <class T>
concept NumericRange = ContiguousContainer<T> && requires {
    requires std::is_arithmetic_v<typename T::value_type>;
};

template <class C> constexpr double mean_of(const C& c);   // 0.0 for an empty range

namespace legacy {                       // the SFINAE spelling
template <class C, class = void> struct is_sized         : std::false_type {};
template <class C, class = void> struct is_indexed       : std::false_type {};
template <class C, class = void> struct is_contiguous    : std::false_type {};
template <class C, class = void> struct is_numeric_range : std::false_type {};

template <class T> constexpr std::enable_if_t<std::is_integral_v<T>, T>       scale(T v);
template <class T> constexpr std::enable_if_t<std::is_floating_point_v<T>, T> scale(T v);
template <class C, std::enable_if_t<is_numeric_range<C>::value, int> = 0>
constexpr double scale(const C& c);
}  // namespace legacy

namespace modern {                       // the concepts spelling
template <Integral T>       constexpr T      scale(T v);
template <FloatingPoint T>  constexpr T      scale(T v);
template <NumericRange C>   constexpr double scale(const C& c);
}  // namespace modern

template <class T> constexpr int rank(const T&);              // 0: unconstrained
template <SizedContainer T>   constexpr int rank(const T&);   // 1
template <IndexedContainer T> constexpr int rank(const T&);   // 2

}  // namespace ladder
```

`--selftest` runs 11 test groups and prints `ok: 0 failure(s)`; the plain run prints the matrix above
plus a side-by-side of both spellings and the three-way `rank`.

## Why this design

**Both spellings in one translation unit.** "Concepts give better errors" is a claim; two overload
sets over the same predicates in the same file turn it into an experiment you can re-run. Every
test that exercises `legacy::scale` also exercises `modern::scale`, and
`test_the_two_spellings_agree` compares five argument types pairwise, so a drift in either
constraint shows up as a failing assertion rather than as a note in a blog post.

**The constraint belongs on the signature, and the seed's third arm does not have one.**
`enable_if_t<!std::is_arithmetic_v<C>, int>` is satisfied by `Opaque`, so the call is selected and
the body fails to compile -- no substitution, no SFINAE, one error inside `mean_of`. Replacing the
condition with `is_numeric_range<C>` moves the decision back to where the compiler is allowed to
reject it. The mutation table below shows both sides of that: with the seed's condition the file
*still builds* (nothing calls it with `Opaque` at runtime), the two probe assertions fail, and a
direct call would be a hard error.

**`mean_of` is shared, deliberately.** If each spelling had its own body, "they agree" would be
testing two implementations of the mean as much as two spellings of the constraint. One body means
the only difference left between the arms is the constraint, which is the variable under study.

**Four concepts instead of one `is_numeric_range`.** The matrix has four independent failure
reasons -- no `size()`, no `operator[]`, no `data()`, element type not arithmetic -- and collapsing
them into one predicate would leave a reader with a single `false` and no way to learn which one
fired. The columns are also what `rank` subsumes over.

**`requires std::is_pointer_v<decltype(c.data())>` earns its line.** A compound requirement
`{ c.data() } -> std::convertible_to<...>` would accept a class with `int data() const`, and the
range-for in `mean_of` would then fail to compile -- the same class of bug as the seed's third arm,
one level deeper. `NonPointerData` in the matrix exists to pin it.

**`rank` is over-constrained on purpose.** Nothing in the item needs three levels; the drill needs a
case where `enable_if` provably cannot express the answer. Two overloads whose signatures differ
only in a defaulted non-type parameter are ambiguous (quoted in `main.cpp`), while two overloads
whose *constraints* are nested are ordered by subsumption, for free, at every call site.

**The probes are concepts because a concrete `requires`-expression is a hard error.**
`requires { ladder::legacy::scale(Opaque{}); }` written inside a non-template function fails to
compile -- there is no substitution to fail, so the expression is simply ill-formed. Wrapping the
same call in `template <class T> concept ScalableByLegacy = requires(T v) { ladder::legacy::scale(v); };`
is what makes the question answerable at all. This is the most useful thing to know about
`requires` before using it as a detection tool.

**Rejected: `std::ranges::contiguous_range`, and `if constexpr` dispatch.**
`std::ranges::contiguous_range` is the right answer for production code and would make most of this
file unnecessary; the item defines its own four concepts because the point is the mechanism, not the
vocabulary type. `if constexpr` dispatch inside a single overload was rejected because it makes
every call compile, which is exactly the property the matrix has to be able to say no to.

## Complexity

There is no runtime work to measure: every constraint is discarded before code generation, and both
spellings produce the same instructions. Measured with `g++ 15 -std=c++23 -O2 -S` on two wrappers
written for this purpose (kept out of `main.cpp`, which inlines everything):

```
_Z10use_legacyi:            _Z10use_moderni:
    endbr64                     endbr64
    leal (%rdi,%rdi), %eax      leal (%rdi,%rdi), %eax
    ret                         ret
```

and `use_legacy_range(const std::vector<int>&)` / `use_modern_range(...)` are instruction-for-
instruction identical, differing only in label numbers. What the two spellings *do* differ in is
compile-time cost, so that is what is measured here -- the same rejected call,
`-fsyntax-only`, output counted with `wc`:

| | legacy (`enable_if` on `Opaque`) | modern (concept on `Opaque`) |
|---|---|---|
| diagnostic lines | 32 | 53 |
| diagnostic bytes | 2575 | 3639 |
| lines quoted from `/usr/include/c++/15/type_traits` | 2 | 0 |
| names the failing requirement | no | yes (`Integral<T>`, `NumericRange<C>`) |
| names the expression that evaluated false | no | yes (`is_integral_v<T> ... evaluated to 'false'`) |

The concept version is **longer**, not shorter: it explains all three candidates instead of stopping
at the first substituting failure. What it buys is that every line is about `scale` and `Opaque`, and
none of them is about `std::enable_if<false, T>::type`. `-fconcepts-diagnostics-depth=2` makes it
longer still; the default is already enough to see the whole chain.

Per-operation answers, since the table above is not per-operation:

| query | cost | where it happens |
|---|---|---|
| `Integral<T>` | one `is_integral_v` | compile time |
| `NumericRange<T>` | 3 expressions + 1 nested requirement, short-circuited | compile time |
| overload resolution for `scale(x)` | ≤3 candidates, ≤2 trait instantiations each | compile time |
| `scale` on `n` elements | one pass, `n` additions + `n` conversions | O(n) time, O(1) space |
| `rank(x)` | 3 candidates, one subsumption check | compile time |

Compile time for this file at `-O0`, one TU: 0.14 s (g++ 15, three runs, `-fsyntax-only`) for 11 test
groups and 38 `static_assert` statements.

## What breaks

Every row below was applied to `main.cpp` in a scratch copy, rebuilt, and the observable recorded.
"Caught by build" means the gate failed; the rows that are *not* caught are the interesting ones.

| mutation | what happens | caught by |
|---|---|---|
| `Integral = std::is_arithmetic_v<T>` (overlaps `FloatingPoint`) | `error: call of overloaded 'scale(double)' is ambiguous`, ×4 | build |
| `IndexedContainer` without the `SizedContainer<T> &&` conjunct | `error: call of overloaded 'rank(std::vector<int>)' is ambiguous`, ×7 -- subsumption needs the conjunct in the *definition*, not just a similar-looking `requires` | build |
| drop `requires std::is_pointer_v<decltype(c.data())>` | the item builds and `NonPointerData` becomes "contiguous": 1 failing assertion | test |
| `NumericRange` without `ContiguousContainer<T> &&` | `static assertion failed` ×3: `vector<bool>`, `deque<int>`, `list<int>` all become numeric ranges, because their `value_type` is arithmetic | build |
| legacy container arm conditioned on `!std::is_arithmetic_v<C>` (the seed's condition) | **still compiles**; 2 failing assertions, because `ScalableByLegacy<Opaque>` is now `true` -- a `requires`-expression does not instantiate the body | test |
| same, but calling `legacy::scale(Opaque{})` directly | no `no matching function` at the signature; the error is inside the body: `no matching function for call to 'mean_of(const Opaque&)'` | build (only when called) |
| drop the `c.size() == 0` guard in `mean_of` | the mean of an empty range is `NaN`, `check_eq(NaN, 0.0)` is false: 3 failing assertions | test |

Two more traps that are not mutations in this file, because they are properties of the language:

* **A `requires`-expression with a concrete type does not protect the program.** Written as
  `requires { ladder::legacy::scale(Opaque{}); }` inside a plain function, there is nothing to
  substitute, and GCC reports `error: no matching function for call to 'scale({anonymous}::Opaque)'`
  followed by `error: no type named 'type' in 'struct std::enable_if<false, {anonymous}::Opaque>'`
  from `/usr/include/c++/15/type_traits`. The two probe concepts exist to be dependent; the false
  start is recorded in `test_requirements_fail_without_a_diagnostic`.
* **A deleted or private member reads as "declared" and behaves as "absent".**
  `DeletedSize::size()` does not satisfy `SizedContainer`, and `PrivateIndex::operator[]` does not
  satisfy `IndexedContainer`, and in both cases the answer is a quiet `false` -- no diagnostic, no
  note, nothing to grep for. `has_size_v<DeletedSize>` agrees, so the C++11 detection idiom has the
  same blind spot.

And the three type-level surprises the matrix pins down:

* `std::vector<bool>` is sized and indexed, and **not** contiguous: it has no `data()`, because a
  proxy reference is not an element. Its `value_type` is `bool`, which is arithmetic, so the naive
  `NumericRange` of mutation 4 accepts it.
* `std::map<int,int>` is sized and not indexable *from a `const&`*: `operator[]` is a non-const
  member. `std::deque<int>` is indexable and not contiguous. `std::list<int>` is neither.
* `std::string` **is** a `NumericRange`: `char` is an integral type and a string is contiguous, so
  `scale("abc") == 98.0`. Pinned by `test_string_is_a_numeric_range` and named in the header; the fix,
  if you want it, is one more conjunct in the definition --
  `&& requires { requires !std::same_as<typename T::value_type, char>; }` -- which is exactly the kind
  of policy decision a concept makes visible instead of hiding in a comment.

## Drills

**D07 · SFINAE → concepts** (`cpp/theory_drills.md`), step by step:

* *Build* the `enable_if` overload set and the identical API with concepts: `ladder::legacy::scale`
  and `ladder::modern::scale`, plus the `requires`-expression concept for "has `.size()` and
  `.data()`" (`ContiguousContainer`, with the extra `is_pointer_v` check). Then, as the drill asks,
  satisfy a concept *partially*: `SizeOnly` satisfies `SizedContainer` and fails `IndexedContainer`,
  and `rank(SizeOnly{}) == 1` is the failure chain arriving at a defined answer.
* *Break*: diff the two diagnostics for a type that satisfies neither. Both are stored: the
  `rank_legacy` block in `main.cpp` and the two-column table in `## Complexity`. The short version is
  that the `enable_if` arm ends in `std::enable_if<false, T>::type` inside
  `/usr/include/c++/15/type_traits`, while the concept arm ends in
  `the required expression 'c.size()' is invalid` next to the line of the concept.

  The two endings, trimmed to the lines that decide the matter:

  ```
  # legacy
  error: no type named 'type' in 'struct std::enable_if<false, {anonymous}::Opaque>'
      using enable_if_t = typename enable_if<_Cond, _Tp>::type;
      ^ /usr/include/c++/15/type_traits:2838

  # modern
  note: constraints not satisfied
  note: the expression 'is_integral_v<T> [with T = <unnamed>::Opaque]' evaluated to 'false'
  note: the required expression 'c.size()' is invalid
      { c.size() } -> std::convertible_to<std::size_t>;
  ```

* *Re-derive*: delete the `//` in front of the `rank_legacy` pair, call it with a `std::vector<int>`,
  and record the ambiguity note. It is the single most convincing piece of the item.
* *Explain*: why concepts improve diagnostics (a constraint is a named, structured expression whose
  normal form survives for ordering and printing, whereas `enable_if` collapses to a `bool`); how
  `requires`-expressions short-circuit (requirements are checked in order, and the nested requirement
  in `NumericRange` is never reached once `ContiguousContainer` has failed -- which is why
  `NumericRange<int>` is a clean `false` and not a diagnostic about `int::value_type`); and what
  subsumption gives for free (`rank`'s three arms,
  `test_subsumption_picks_the_most_constrained_arm`).
* *Done when*: both error messages are stored side by side with a comment on the difference. Done.

**W14 · `static_assert`, traits, detection idiom** (15 min):

* `same_as_trait` / `same_as_v` is the hand-written `is_same_v`-equivalent, asserted equal to
  `std::is_same_v` both on a match and on a mismatch.
* The two `static_assert` pairs the drill asks for: `std::is_nothrow_move_constructible_v` and
  `std::is_trivially_copyable_v` for `std::vector<int>`, `std::string` and `std::array<int,3>` (all
  true), and for `ThrowingMove` (both false, because of the user-provided move constructor).
* `has_size_v` is the `void_t` detector, and `test_detection_trait_and_concept_agree` asserts that it
  answers identically to `SizedContainer` on eight types, including the two where the answer
  surprises: `PrivateIndex` true, `DeletedSize` false.
* One intentionally failing `static_assert`, commented out, with the compiler's text recorded
  verbatim: `error: static assertion failed: std::string is trivially copyable`, three lines of output
  in total. The contrast with a concept failure -- which names the type, the requirement and the
  expression that evaluated false -- is the reason to keep the two records next to each other.

## Provenance

Seed: `cpp/examples/template_sfinae.cpp` (46 lines) — the three `enable_if` overloads of `process`,
printed with `std::cout`, no tests, one `main`. It is used for the *shape* of the problem (one name,
three arms: integral / floating point / container) and for the flaw in the third arm —
`!std::is_arithmetic` standing in for "is iterable" — which is reproduced as a mutation above rather
than shipped. Nothing was copied: the seed's `process` prints and returns `void`, this item's `scale`
computes and is tested, and the seed has no concepts at all.

Everything else is new: the four concepts, the `legacy`/`modern` duplication, `rank` and the
subsumption argument, the 16-row capability matrix, the eleven test groups, and the two probe
concepts (`ScalableByLegacy`, `ScalableByModern`). The decisions the seed cannot answer —
`mean_of` shared between the spellings, `ContiguousContainer` checking `is_pointer_v`,
`NumericRange` as a conjunction rather than as one `requires`-body — are argued in
`## Why this design`.

Measured on this machine and quoted as measured: `g++ 15.2.0`, `-std=c++23`, libstdc++ 15;
diagnostic counts from `-fsyntax-only` output through `wc -l` / `wc -c`; the assembly from
`-O2 -S`. The `-fsanitize=address,undefined` build is clean, as expected for a file whose entire
payload is compile-time; `--selftest` reports `ok: 0 failure(s)` at `-O0`, `-O2` and under both
sanitizers.
