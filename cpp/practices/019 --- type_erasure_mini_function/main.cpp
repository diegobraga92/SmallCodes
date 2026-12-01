/// @file
/// A mini `std::function`: type erasure without a library.
///
/// * **Type erasure is one non-template class plus one template "model" per target type.** The
///   class `mini_function<R(Args...)>` never mentions the callable it stores; the callable appears
///   only in a table of function pointers (`detail::ops`) that a *variable template* instantiates
///   once per (target type, signature) pair. The linker folds duplicate instantiations across
///   translation units, so the whole mechanism costs one section per distinct target type.
/// * **The table has five slots**: invoke, destroy, move-into-buffer, copy-into-buffer, and the
///   `type_info` that makes `target<T>()` possible. Everything the erased type must do at runtime
///   is one of those five. That is the entire design; the rest is storage management.
/// * **Small-buffer optimisation, measured not assumed.** 24 bytes inline here, so a small lambda
///   allocates nothing; the same target inside `std::function` on libstdc++ 15 allocates once,
///   because its `_Any_data` inline buffer is 16 bytes. `allocations()` counts heap targets, and
///   the tests assert exact numbers instead of believing the comment.
/// * **Perfect forwarding is load-bearing.** The constructor forwards into `std::construct_at`
///   (inline) or `::operator new` + `construct_at` (heap). Writing `construct_at(p, fn)` instead of
///   `construct_at(p, std::forward<F>(fn))` compiles, passes every behaviour test, and silently
///   copies an rvalue — `test_forwarding_into_storage` counts that copy.
/// * **Moving a small target must re-seat the pointer.** For an inline target, `target_` points
///   into this object's own `buffer_`, so a `memcpy` of the object leaves it pointing at the source.
///   The move path calls `move_into`, which constructs in the destination buffer and returns the
///   new address; the source is destroyed and left empty. For a heap target the pointer is stolen
///   and no allocation happens. `move_into` requires `is_nothrow_move_constructible`: a target
///   whose move can throw is stored on the heap even when it is tiny.
/// * **Over-aligned targets need aligned new.** `::operator new(size)` promises only
///   `alignof(std::max_align_t)`, so a callable declared `alignas(32)` takes the C++17 aligned
///   overload -- with the matching aligned `delete`, since the allocation must be released by the
///   function that made it.
/// * **`operator()` is `const` and calls through `void*`.** That is not an accident: it is what
///   lets `[n = 0]() mutable { return ++n; }` work inside `std::function` too. A const-qualified
///   invoke slot would reject every mutable lambda.
/// * **Copying a move-only target yields an empty function.** The copy slot is `nullptr` for such
///   targets, so `mini_function` can hold a lambda capturing a `unique_ptr`. `std::function`
///   refuses those at compile time instead, which is why C++23 added `std::move_only_function`.
///   The README argues both choices; the test pins ours.
/// * **An empty function throws.** `std::bad_function_call` from `<functional>`, derived so a catch
///   block written for the standard type still works.
///
/// The file also demonstrates the forwarding drill: `Counting` records copies and moves of the
/// callable itself, so every claim above about "no copy" is a number in a test.

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>
#include <functional>
#include <memory>
#include <new>
#include <string>
#include <string_view>
#include <type_traits>
#include <typeinfo>
#include <utility>
#include <vector>

namespace ladder {

namespace detail {

/// Bytes available for an inline target: three pointers, which is enough for a lambda that
/// captures a couple of small values or a single pointer.
inline constexpr std::size_t kInlineSize = 3 * sizeof(void*);
inline constexpr std::size_t kInlineAlign = alignof(std::max_align_t);

/// The erased callable: what `F` can do, expressed as five function pointers.
///
/// `invoke` takes `void*` rather than `const void*` on purpose -- see the `mutable` lambda note in
/// the file header. `destroy` also releases heap storage when `heap` is true. `move_into` and
/// `copy_into` construct the target in raw storage and return its address, or `nullptr` when the
/// target cannot be copied.
template <class R, class... Args>
struct ops {
    R (*invoke)(void*, Args&&...);
    void (*destroy)(void*, bool) noexcept;
    void* (*move_into)(void*, void*) noexcept;
    void* (*copy_into)(void*, const void*);
    const std::type_info* type;
};

/// A target is stored inline only when it fits, is not over-aligned, and can be moved without
/// throwing: the move constructor of `mini_function` is `noexcept`, so a throwing move inside the
/// buffer would be `std::terminate`.
///
/// The alignment clause is defensive rather than load-bearing: `sizeof(F)` is always at least
/// `alignof(F)`, so with a 24-byte buffer and 16-byte `max_align` alignment an over-aligned type is
/// already excluded by the size test. It stays because it states the invariant the buffer relies on
/// and would start to matter the moment `kInlineSize` grew past `kInlineAlign`.
template <class F>
inline constexpr bool fits_inline = sizeof(F) <= kInlineSize && alignof(F) <= kInlineAlign &&
                                    std::is_nothrow_move_constructible_v<F>;

/// `::operator new(size)` guarantees only `alignof(std::max_align_t)` alignment. A callable declared
/// `alignas(32)` therefore needs the C++17 aligned overloads, or it lands on a 16-byte boundary and
/// every access to it is undefined behaviour -- silently, since x86-64 tolerates most misaligned
/// scalars and the allocator often happens to return a nicely aligned block anyway.
template <class F>
inline constexpr bool needs_aligned_new = alignof(F) > alignof(std::max_align_t);

template <class F>
[[nodiscard]] inline void* allocate_block() {
    if constexpr (needs_aligned_new<F>) {
        return ::operator new(sizeof(F), std::align_val_t{alignof(F)});
    } else {
        return ::operator new(sizeof(F));
    }
}

template <class F>
inline void release_block(void* block) noexcept {
    if constexpr (needs_aligned_new<F>) {
        ::operator delete(block, std::align_val_t{alignof(F)});
    } else {
        ::operator delete(block);
    }
}

}  // namespace detail

/// Thrown when an empty `mini_function` is called. Derived from the standard type, so a handler
/// written for `std::bad_function_call` catches it unchanged.
struct bad_function_call : std::bad_function_call {
    [[nodiscard]] const char* what() const noexcept override { return "ladder::bad_function_call"; }
};

namespace detail {

/// Heap-stored targets constructed so far. One counter for the whole program: `allocations()` is a
/// diagnostic, not a policy.
inline std::size_t heap_targets = 0;

/// One `ops` table per (target type, signature) pair, built by the compiler from this variable
/// template and emitted once: the table is the *only* place the erased type `F` is mentioned.
template <class F, class R, class... Args>
inline constexpr ops<R, Args...> ops_for{
    // invoke: `void*`, not `const void*` -- a `mutable` lambda must be callable from a `const`
    // mini_function, exactly as `std::function` allows.
    [](void* object, Args&&... args) -> R {
        F* callable = static_cast<F*>(object);
        if constexpr (std::is_void_v<R>) {
            (*callable)(std::forward<Args>(args)...);
        } else {
            return (*callable)(std::forward<Args>(args)...);
        }
    },
    // destroy: run the destructor, then release the block when the target lived on the heap.
    [](void* object, bool heap) noexcept {
        std::destroy_at(static_cast<F*>(object));
        if (heap) {
            release_block<F>(object);
        }
    },
    // move_into: only ever called for an inline target, so `destination` is this object's buffer.
    [](void* destination, void* source) noexcept -> void* {
        F* moved = std::construct_at(static_cast<F*>(destination),
                                     std::move(*static_cast<F*>(source)));
        std::destroy_at(static_cast<F*>(source));
        return moved;
    },
    // copy_into: the model knows its own size, so it is the model that decides inline versus heap.
    [](void* destination, const void* source) -> void* {
        if constexpr (!std::is_copy_constructible_v<F>) {
            (void)destination;
            (void)source;
            return nullptr;  // move-only target: the copy will be empty
        } else if constexpr (fits_inline<F>) {
            return std::construct_at(static_cast<F*>(destination),
                                     *static_cast<const F*>(source));
        } else {
            (void)destination;
            ++heap_targets;
            return std::construct_at(static_cast<F*>(allocate_block<F>()),
                                     *static_cast<const F*>(source));
        }
    },
    &typeid(F),
};

/// CTAD support: map a callable to the signature it implements. The primary template handles
/// function pointers and bare signatures; the partial specialisation handles anything with a
/// single `operator()`, which covers lambdas, `std::function` and hand-written functors. A functor
/// with overloaded `operator()` has no single signature and fails to deduce -- deliberately.
template <class F>
struct signature;

template <class R, class... Args>
struct signature<R(Args...)> {
    using type = R(Args...);
};
template <class R, class... Args>
struct signature<R (*)(Args...)> {
    using type = R(Args...);
};
template <class R, class... Args>
struct signature<R (*)(Args...) noexcept> {
    using type = R(Args...);
};
template <class C, class R, class... Args>
struct signature<R (C::*)(Args...)> {
    using type = R(Args...);
};
template <class C, class R, class... Args>
struct signature<R (C::*)(Args...) const> {
    using type = R(Args...);
};
template <class C, class R, class... Args>
struct signature<R (C::*)(Args...) noexcept> {
    using type = R(Args...);
};
template <class C, class R, class... Args>
struct signature<R (C::*)(Args...) const noexcept> {
    using type = R(Args...);
};

template <class F, class = void>
struct signature_of : signature<F> {};

template <class F>
struct signature_of<F, std::void_t<decltype(&F::operator())>>
    : signature<decltype(&F::operator())> {};

}  // namespace detail

/// Type-erased callable: one class for every target type, one table per target type.
template <class Signature>
class mini_function;

template <class R, class... Args>
class mini_function<R(Args...)> {
public:
    /// Bytes available before a target is moved to the heap. Public so tests and callers can reason
    /// about the threshold instead of guessing it.
    static constexpr std::size_t inline_size = detail::kInlineSize;
    static constexpr std::size_t inline_align = detail::kInlineAlign;

    mini_function() noexcept = default;
    mini_function(std::nullptr_t) noexcept {}

    /// Stores any callable invocable as `R(Args...)`. Perfect forwarding matters twice here: the
    /// target is *built* from `std::forward<F>`, and only callables that can be moved without
    /// throwing are eligible for the inline buffer.
    template <class F>
        requires(!std::is_same_v<std::remove_cvref_t<F>, mini_function> &&
                 std::is_invocable_r_v<R, std::remove_cvref_t<F>&, Args...>)
    mini_function(F&& function) {
        using target_type = std::remove_cvref_t<F>;
        ops_ = &detail::ops_for<target_type, R, Args...>;
        if constexpr (detail::fits_inline<target_type>) {
            target_ = std::construct_at(reinterpret_cast<target_type*>(buffer_),
                                        std::forward<F>(function));
        } else {
            ++detail::heap_targets;
            target_ = std::construct_at(
                static_cast<target_type*>(detail::allocate_block<target_type>()),
                std::forward<F>(function));
        }
    }

    /// Copies the target. A move-only target has no copy slot, so the copy is empty -- see the
    /// README for why that beats a compile error here and a throw there.
    mini_function(const mini_function& other) : ops_(other.ops_) {
        if (ops_ == nullptr) {
            return;
        }
        target_ = ops_->copy_into(buffer_, other.target_);
        if (target_ == nullptr) {
            ops_ = nullptr;
        }
    }

    mini_function(mini_function&& other) noexcept : ops_(other.ops_) {
        if (ops_ == nullptr) {
            return;
        }
        adopt(other);
    }

    /// Copy-and-move: the copy is built first, so a throwing copy constructor of the target leaves
    /// `*this` untouched. The cost is that assigning over an existing heap target frees and
    /// reallocates instead of reusing the block.
    mini_function& operator=(const mini_function& other) {
        if (this != &other) {
            mini_function copy(other);
            *this = std::move(copy);
        }
        return *this;
    }

    mini_function& operator=(mini_function&& other) noexcept {
        if (this != &other) {
            reset();
            ops_ = other.ops_;
            if (ops_ != nullptr) {
                adopt(other);
            }
        }
        return *this;
    }

    ~mini_function() { reset(); }

    /// Calls the target. `const` because `std::function` is callable from a `const` context, and
    /// because a callable's own `const`-ness belongs to the callable, not to the wrapper.
    R operator()(Args... args) const {
        if (ops_ == nullptr) {
            throw bad_function_call{};
        }
        return ops_->invoke(target_, std::forward<Args>(args)...);
    }

    [[nodiscard]] bool empty() const noexcept { return ops_ == nullptr; }
    explicit operator bool() const noexcept { return ops_ != nullptr; }

    /// Destroys the target and leaves the function empty. Idempotent.
    void reset() noexcept {
        if (ops_ != nullptr) {
            ops_->destroy(target_, !is_inline());
        }
        ops_ = nullptr;
        target_ = nullptr;
    }

    /// Three moves, no allocation for inline targets: the only correct way to swap two objects
    /// whose `target_` may point into their own storage.
    void swap(mini_function& other) noexcept {
        mini_function mine(std::move(*this));
        *this = std::move(other);
        other = std::move(mine);
    }

    /// `typeid(void)` when empty -- the standard library's convention.
    [[nodiscard]] const std::type_info& target_type() const noexcept {
        return ops_ != nullptr ? *ops_->type : typeid(void);
    }

    /// Access to the stored target when its exact type is known. `nullptr` for anything else,
    /// including after a copy of a move-only target.
    template <class F>
    F* target() noexcept {
        return ops_ != nullptr && *ops_->type == typeid(F) ? static_cast<F*>(target_) : nullptr;
    }

    template <class F>
    const F* target() const noexcept {
        return ops_ != nullptr && *ops_->type == typeid(F) ? static_cast<const F*>(target_) : nullptr;
    }

    /// Heap-stored targets constructed so far, over every signature -- the number behind "a small
    /// lambda allocates nothing".
    [[nodiscard]] static std::size_t allocations() noexcept { return detail::heap_targets; }
    static void reset_allocations() noexcept { detail::heap_targets = 0; }

private:
    /// Takes `other`'s target: an inline target is constructed in our buffer (its address changes,
    /// which is why the pointer cannot be copied), a heap target is stolen outright.
    void adopt(mini_function& other) noexcept {
        if (other.is_inline()) {
            target_ = ops_->move_into(buffer_, other.target_);
        } else {
            target_ = other.target_;
        }
        other.ops_ = nullptr;
        other.target_ = nullptr;
    }

    [[nodiscard]] bool is_inline() const noexcept {
        return target_ == static_cast<const void*>(buffer_);
    }

    const detail::ops<R, Args...>* ops_ = nullptr;
    void* target_ = nullptr;
    alignas(detail::kInlineAlign) std::byte buffer_[detail::kInlineSize]{};
};

/// CTAD: `mini_function twice = [](int v) { return v * 2; };` -- the signature is read off the
/// callable's `operator()`, so the variable needs no template argument.
template <class F>
mini_function(F) -> mini_function<typename detail::signature_of<std::remove_cvref_t<F>>::type>;

}  // namespace ladder

// ---------------------------------------------------------------------------
// Instrumented callables. These exist only to make the claims above measurable:
// a "no copy" comment becomes an integer in an assertion.
// ---------------------------------------------------------------------------

namespace {

/// Counts how many times the *wrapper* copies or moves the callable. If the constructor forgot
/// `std::forward`, `copies` is 1 where the test expects 0.
struct Counting {
    static inline int copies = 0;
    static inline int moves = 0;

    int offset = 0;

    Counting() = default;
    explicit Counting(int offset) : offset(offset) {}
    Counting(const Counting& other) : offset(other.offset) { ++copies; }
    Counting(Counting&& other) noexcept : offset(other.offset) {
        ++moves;
        other.offset = -1;
    }
    Counting& operator=(const Counting&) = default;
    Counting& operator=(Counting&&) = default;

    int operator()(int value) const { return value + offset; }

    static void reset() {
        copies = 0;
        moves = 0;
    }
};

/// Move constructor that can throw: legal, common in hand-written types, and enough to keep the
/// target out of the inline buffer even though it is one byte.
struct ThrowingMove {
    ThrowingMove() = default;
    ThrowingMove(ThrowingMove&&) {}  // no noexcept: not eligible for the inline buffer
    ThrowingMove(const ThrowingMove&) = default;
    int operator()(int value) const { return value + 1; }
};

/// Move-only callable: a lambda capturing a `unique_ptr` has exactly this shape. `std::function`
/// cannot hold it; `mini_function` can, at the price of a copy that is empty.
struct MoveOnly {
    std::unique_ptr<int> value;

    explicit MoveOnly(int initial) : value(std::make_unique<int>(initial)) {}
    MoveOnly(MoveOnly&&) noexcept = default;
    MoveOnly& operator=(MoveOnly&&) noexcept = default;
    MoveOnly(const MoveOnly&) = delete;
    MoveOnly& operator=(const MoveOnly&) = delete;
    ~MoveOnly() = default;

    int operator()() const { return *value; }
};

/// Over-aligned callable: 24 bytes of payload declared `alignas(32)`, so `sizeof` rounds up to 32.
/// It is too big for the buffer anyway -- but the interesting part is that the *heap* block also has
/// to honour the alignment, which plain `::operator new(size)` does not promise.
struct alignas(32) OverAligned {
    char payload[24]{};

    int operator()(int value) const { return value + static_cast<int>(payload[0]); }
};

int failures = 0;

/// Records a failed expectation without aborting the whole suite.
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

void test_empty_function() {
    ladder::mini_function<int(int)> empty;

    check(empty.empty(), "a default-constructed function is empty");
    check(!static_cast<bool>(empty), "and converts to false");
    check(empty.target_type() == typeid(void), "an empty function reports typeid(void)");

    bool caught = false;
    try {
        (void)empty(7);
    } catch (const ladder::bad_function_call&) {
        caught = true;
    }
    check(caught, "calling an empty function throws ladder::bad_function_call");

    // The derived type is still a std::bad_function_call, so a handler written for the standard
    // type works without knowing about this one.
    caught = false;
    try {
        (void)empty(7);
    } catch (const std::bad_function_call&) {
        caught = true;
    }
    check(caught, "and it is catchable as std::bad_function_call");

    empty.reset();  // must be a no-op, not a crash
    check(empty.empty(), "reset on an empty function stays empty");

    ladder::mini_function<int(int)> null(nullptr);
    check(null.empty(), "nullptr construction gives an empty function");
}

void test_inline_target_does_not_allocate() {
    using signature = int(int);
    ladder::mini_function<signature>::reset_allocations();

    const int factor = 3;
    auto times = [factor](int value) { return value * factor; };

    ladder::mini_function<signature> tripled = times;

    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{0},
             "a lambda capturing one int is stored inline: zero allocations");
    check_eq(tripled(5), 15, "the inline target is called");

    auto* stored = tripled.target<decltype(times)>();
    check(stored != nullptr, "target<T>() finds the stored lambda by its exact type");
    check_eq((*stored)(2), 6, "and the pointer leads to the live target");

    check(tripled.target_type() == typeid(decltype(times)), "target_type() names the stored type");
    check(tripled.target_type() != typeid(void), "a non-empty function is not typeid(void)");
    check(tripled.target<int>() == nullptr, "target<int>() on a lambda target is null");
}

void test_forwarding_into_storage() {
    using signature = int(int);

    Counting::reset();
    ladder::mini_function<signature> from_prvalue = Counting{10};
    check_eq(Counting::copies, 0, "constructing from a prvalue copies the callable zero times");
    check_eq(Counting::moves, 1, "and moves it exactly once, into storage");
    check_eq(from_prvalue(5), 15, "the forwarded target works");

    Counting::reset();
    Counting lvalue{20};
    ladder::mini_function<signature> from_lvalue = lvalue;
    check_eq(Counting::copies, 1, "an lvalue argument is copied -- that one is unavoidable");
    check_eq(Counting::moves, 0, "and not moved");

    Counting::reset();
    ladder::mini_function<signature> from_move = std::move(lvalue);
    check_eq(Counting::moves, 1, "std::move at the call site becomes one move into storage");
    check_eq(Counting::copies, 0, "with no copy anywhere");
    check_eq(lvalue.offset, -1, "and the caller's object was left moved-from");
}

void test_heap_target_allocates_once() {
    using signature = int(int);
    ladder::mini_function<signature>::reset_allocations();

    auto big = [payload = std::array<char, 64>{}](int value) {
        return value + static_cast<int>(payload[0]);
    };
    ladder::mini_function<signature> first = big;
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{1},
             "a 64-byte capture exceeds the 24-byte buffer: exactly one allocation");
    check_eq(first(3), 3, "the heap target is called");

    ladder::mini_function<signature> moved = std::move(first);
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{1},
             "moving a heap target steals the pointer instead of allocating");
    check(first.empty(), "the moved-from function is empty");
    check_eq(moved(3), 3, "and the moved-to function still calls the target");

    ladder::mini_function<signature> copied = moved;
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{2},
             "copying a heap target allocates a second block");
    check_eq(copied(3), 3, "the copy is independent and callable");

    first = moved;
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{3},
             "copy assignment builds through a temporary: one more allocation");
    check_eq(first(3), 3, "the assigned function works");
}

void test_throwing_move_goes_to_the_heap() {
    using signature = int(int);
    ladder::mini_function<signature>::reset_allocations();

    ladder::mini_function<signature> function = ThrowingMove{};
    check_eq(sizeof(ThrowingMove), std::size_t{1}, "the target is one byte, far inside the buffer");
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{1},
             "but its move can throw, so it is stored on the heap anyway");
    check_eq(function(1), 2, "and it is callable");
}

void test_over_aligned_target_gets_aligned_storage() {
    using signature = int(int);
    static_assert(sizeof(OverAligned) > ladder::mini_function<signature>::inline_size,
                  "an over-aligned target never fits inline: sizeof is at least the alignment");
    ladder::mini_function<signature>::reset_allocations();

    ladder::mini_function<signature> function = OverAligned{};
    check_eq(sizeof(OverAligned), std::size_t{32}, "alignment rounds the size up to 32 bytes");
    check_eq(ladder::mini_function<signature>::allocations(), std::size_t{1},
             "so the target lives in one heap block");

    auto* stored = function.target<OverAligned>();
    check(stored != nullptr, "the target is reachable through target<T>()");
    check_eq(reinterpret_cast<std::uintptr_t>(stored) % alignof(OverAligned), std::uintptr_t{0},
             "and the block honours the 32-byte alignment request");
    check_eq(function(2), 2, "the over-aligned target is callable");
}

void test_copy_semantics_are_independent() {
    // A mutable lambda keeps its state in the target. Copying the mini_function copies that state,
    // so both count from the same value and then diverge -- exactly like std::function.
    auto counter = [next = 0]() mutable { return ++next; };
    ladder::mini_function<int()> a = counter;

    check_eq(a(), 1, "first call");
    check_eq(a(), 2, "the state lives in the target, not in the wrapper");

    ladder::mini_function<int()> b = a;
    check_eq(b(), 3, "the copy starts from the copied state");
    check_eq(a(), 3, "and the copy's call bumped the copy's own counter only");

    // A reference capture is shared instead -- convenient, and a dangling bug waiting for a
    // shorter lifetime (see the drills).
    int shared = 100;
    auto reader = [&shared]() { return ++shared; };
    ladder::mini_function<int()> c = reader;
    ladder::mini_function<int()> d = c;
    check_eq(c(), 101, "a reference capture sees the same variable");
    check_eq(d(), 102, "from both copies");
    check_eq(shared, 102, "and the variable itself is what moved");
}

void test_move_re_seats_an_inline_target() {
    using signature = int(int);
    auto doubled = [](int value) { return value * 2; };

    ladder::mini_function<signature> original = doubled;
    const auto* before = original.target<decltype(doubled)>();

    ladder::mini_function<signature> moved = std::move(original);
    const auto* after = moved.target<decltype(doubled)>();

    check(original.empty(), "the moved-from function is empty");
    check(before != after, "the inline target lives at a new address: the pointer was re-seated");
    check_eq(moved(21), 42, "and the moved-to function calls it correctly");
}

void test_move_only_target() {
    using signature = int();

    ladder::mini_function<signature> function = MoveOnly{7};
    check(static_cast<bool>(function), "a move-only callable is accepted");
    check_eq(function(), 7, "and callable");
    check(function.target<MoveOnly>() != nullptr, "target<MoveOnly>() finds it");

    ladder::mini_function<signature> copy = function;
    check(copy.empty(), "copying a move-only target yields an empty function, not a compile error");
    check(copy.target_type() == typeid(void), "and the copy reports typeid(void)");
    check_eq(function(), 7, "while the original is untouched");

    ladder::mini_function<signature> moved = std::move(function);
    check(!moved.empty(), "the move works");
    check_eq(moved(), 7, "and carries the unique_ptr with it");
    check(function.empty(), "leaving the source empty");

    // std::function cannot hold this target at all -- the next line is a compile error, which is
    // why C++23 added std::move_only_function.
    // std::function<int()> standard = MoveOnly{7};
}

void test_void_and_reference_arguments() {
    std::string log;
    ladder::mini_function<void(std::string)> append = [&log](std::string text) { log += text; };
    append(std::string("ab"));
    append("cd");  // const char* converts to std::string, then arrives as an rvalue
    check_eq(log, std::string("abcd"), "a void target is invoked for its effect");

    ladder::mini_function<void(std::string&)> shout = [](std::string& text) { text += '!'; };
    shout(log);
    check_eq(log, std::string("abcd!"), "a reference parameter is passed through untouched");

    ladder::mini_function<std::string()> make = [] { return std::string("made"); };
    check_eq(make(), std::string("made"), "a returned value comes back intact");
}

void test_vector_of_functions() {
    std::vector<ladder::mini_function<int(int)>> pipeline;
    for (int step = 1; step <= 8; ++step) {
        const int factor = step;
        pipeline.push_back([factor](int value) { return value * factor; });
    }
    check(pipeline.size() == 8, "eight steps stored in one vector");

    int value = 1;
    for (const auto& step : pipeline) {
        value = step(value);
    }
    check_eq(value, 40320, "1*2*...*8: every callable survived the reallocations");

    static_assert(std::is_nothrow_move_constructible_v<ladder::mini_function<int(int)>>,
                  "vector growth moves the wrappers; a throwing move would copy instead");
}

void test_swap_and_assignment() {
    ladder::mini_function<int(int)> plus = [](int value) { return value + 1; };
    ladder::mini_function<int(int)> minus = [](int value) { return value - 1; };

    plus.swap(minus);
    check_eq(plus(10), 9, "swap exchanged the targets");
    check_eq(minus(10), 11, "in both directions");

    ladder::mini_function<int(int)> assigned;
    assigned = plus;
    check_eq(assigned(1), 0, "copy assignment installs the same behaviour");

    ladder::mini_function<int(int)>& alias = assigned;
    assigned = alias;
    check_eq(assigned(1), 0, "self-assignment leaves the target intact");
    assigned = std::move(alias);
    check_eq(assigned(1), 0, "self-move leaves the target intact");

    ladder::mini_function<int(int)> stolen;
    stolen = std::move(assigned);
    check_eq(stolen(1), 0, "move assignment transfers the target");
    check(assigned.empty(), "and empties the source");
}

void test_ctad_and_std_function_parity() {
    ladder::mini_function twice = [](int value) { return value * 2; };
    check_eq(twice(21), 42, "CTAD read the signature off the lambda");

    ladder::mini_function square = [](double value) { return value * value; };
    static_assert(std::is_same_v<decltype(square), ladder::mini_function<double(double)>>,
                  "a double parameter deduces double(double)");

    ladder::mini_function pointer = +[](int value) { return value - 1; };
    static_assert(std::is_same_v<decltype(pointer), ladder::mini_function<int(int)>>,
                  "a function pointer deduces from its own type, with no operator() to inspect");

    std::function<int(int)> standard = [](int value) { return value + 5; };
    ladder::mini_function wrapped = standard;
    check_eq(wrapped(5), 10, "a std::function can be wrapped -- the behaviour matches");

    ladder::mini_function<int(int)> ours = [](int value) { return value + 5; };
    check_eq(ours(5), standard(5), "same answer as std::function for the same target");
}

int run_tests() {
    test_empty_function();
    test_inline_target_does_not_allocate();
    test_forwarding_into_storage();
    test_heap_target_allocates_once();
    test_throwing_move_goes_to_the_heap();
    test_over_aligned_target_gets_aligned_storage();
    test_copy_semantics_are_independent();
    test_move_re_seats_an_inline_target();
    test_move_only_target();
    test_void_and_reference_arguments();
    test_vector_of_functions();
    test_swap_and_assignment();
    test_ctad_and_std_function_parity();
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

    // One vector holds unrelated callables because the type is erased: a lambda, a function pointer
    // and a std::function sit side by side, and calling any of them is one indirect call.
    std::vector<ladder::mini_function<int(int)>> pipeline;
    pipeline.push_back([](int value) { return value + 1; });
    pipeline.push_back(+[](int value) { return value * 3; });
    std::function<int(int)> standard = [](int value) { return value - 4; };
    pipeline.push_back(standard);

    int value = 5;
    std::printf("pipeline starting at %d:", value);
    for (const auto& step : pipeline) {
        value = step(value);
        std::printf(" %d", value);
    }
    std::printf("\n");

    using signature = int(int);
    ladder::mini_function<signature>::reset_allocations();
    ladder::mini_function<signature> small = [](int v) { return v; };
    const std::size_t small_cost = ladder::mini_function<signature>::allocations();
    ladder::mini_function<signature> large = [pad = std::array<char, 64>{}](int v) {
        return v + static_cast<int>(pad[0]);
    };
    const std::size_t large_cost = ladder::mini_function<signature>::allocations() - small_cost;

    std::printf("sizeof(mini_function<int(int)>) = %zu, sizeof(std::function<int(int)>) = %zu\n",
                sizeof(ladder::mini_function<signature>), sizeof(std::function<signature>));
    std::printf("small target: %zu allocation(s), value %d\n", small_cost, small(2));
    std::printf("large target: %zu allocation(s), value %d\n", large_cost, large(2));

    ladder::mini_function<int(int)> empty;
    try {
        (void)empty(1);
    } catch (const std::bad_function_call& error) {
        std::printf("calling an empty function threw: %s\n", error.what());
    }

    return status;
}


