/// @file
/// A minimal `unique_ptr`: sole ownership, expressed by two deletions and two noexcept moves,
/// plus the two operations that actually matter -- `reset` and `release`.
///
/// What this item pins down:
///
/// * **Sole ownership is the deleted copy.** `= delete` on the copy operations is the entire
///   safety argument; everything else is convenience.
/// * **The size must stay one pointer.** No deleter, no stored pointer-to-deleter, no
///   `[[no_unique_address]]` trickery: `static_assert(sizeof(UniquePtr<T>) == sizeof(T*))`
///   fails the moment somebody adds a member "just for diagnostics".
/// * **`reset` deletes the old value *after* taking the new one.** Self-`reset(p.get())`
///   would otherwise free the pointer it is about to store.
/// * **A moved-from pointer is null**, so `operator bool`, `get` and destruction all behave
///   without a special case -- the same discipline as items 001 and 002.

#include <cstdio>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

/// Owns a single object and deletes it on destruction.
template <class T>
class UniquePtr {
public:
    /// Owns nothing.
    constexpr UniquePtr() noexcept = default;

    /// Takes ownership of an already-allocated object (may be null).
    explicit constexpr UniquePtr(T* pointer) noexcept : pointer_(pointer) {}

    /// Deletes the owned object, if any.
    ~UniquePtr() { reset(); }

    UniquePtr(const UniquePtr&) = delete;
    UniquePtr& operator=(const UniquePtr&) = delete;

    /// Transfers ownership; the source becomes null.
    constexpr UniquePtr(UniquePtr&& other) noexcept
        : pointer_(std::exchange(other.pointer_, nullptr)) {}

    /// Deletes what is owned, then takes `other`'s pointer.
    UniquePtr& operator=(UniquePtr&& other) noexcept {
        // why the alias check: `p = std::move(alias_of_p)` must not delete what it steals.
        if (this != &other) {
            reset(other.release());
        }
        return *this;
    }

    /// Assigning `nullptr` clears the pointer.
    UniquePtr& operator=(std::nullptr_t) noexcept {
        reset();
        return *this;
    }

    /// The owned pointer, or null.
    [[nodiscard]] constexpr T* get() const noexcept { return pointer_; }

    /// Dereferences the owned object.
    constexpr T& operator*() const noexcept { return *pointer_; }

    /// Member access on the owned object.
    constexpr T* operator->() const noexcept { return pointer_; }

    /// Whether anything is owned.
    [[nodiscard]] explicit constexpr operator bool() const noexcept { return pointer_ != nullptr; }

    /// Gives up ownership without deleting; the caller is now responsible.
    [[nodiscard]] constexpr T* release() noexcept { return std::exchange(pointer_, nullptr); }

    /// Deletes the owned object and takes `pointer` instead.
    ///
    /// why the temporary: `pointer_` must already hold the new value when the old object's
    /// destructor runs, because a destructor is allowed to look back at the owner.
    ///
    /// Not aliasing-safe, and deliberately so: `reset(get())` stores the pointer it is about
    /// to free, which is the same hazard `std::unique_ptr::reset` has. The guard against
    /// `p = std::move(p)` lives in move assignment, where it costs one comparison.
    void reset(T* pointer = nullptr) noexcept {
        T* old = std::exchange(pointer_, pointer);
        delete old;
    }

    /// Exchanges ownership with another pointer.
    constexpr void swap(UniquePtr& other) noexcept { std::swap(pointer_, other.pointer_); }

private:
    T* pointer_ = nullptr;
};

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

/// Counts its own instances, so a leak or a double delete is visible.
struct Tracked {
    static inline int live = 0;

    Tracked() { ++live; }
    ~Tracked() { --live; }
    Tracked(const Tracked&) = delete;
    Tracked& operator=(const Tracked&) = delete;

    int value = 0;
};

using TrackedPtr = ladder::UniquePtr<Tracked>;
using IntPtr = ladder::UniquePtr<int>;

// The contract, asserted at compile time rather than described in a comment.
static_assert(!std::is_copy_constructible_v<IntPtr>);
static_assert(!std::is_copy_assignable_v<IntPtr>);
static_assert(std::is_nothrow_move_constructible_v<IntPtr>);
static_assert(std::is_nothrow_move_assignable_v<IntPtr>);
static_assert(std::is_nothrow_destructible_v<IntPtr>);
static_assert(sizeof(IntPtr) == sizeof(int*), "a unique_ptr must not carry state");

void test_destructor_deletes_once() {
    check_eq(Tracked::live, 0, "no tracked objects yet");
    {
        const TrackedPtr pointer(new Tracked);
        check_eq(Tracked::live, 1, "the object is alive");
    }
    check_eq(Tracked::live, 0, "the destructor deleted it exactly once");
}

void test_operator_star_and_arrow_reach_the_object() {
    TrackedPtr pointer(new Tracked);
    (*pointer).value = 7;
    pointer->value += 1;
    check_eq((*pointer).value, 8, "operator* and operator-> address the same object");
    check_eq(pointer.get()->value, 8, "get() agrees");
    check(static_cast<bool>(pointer), "an owning pointer is truthy");
}

void test_move_transfers_and_nulls_the_source() {
    TrackedPtr source(new Tracked);
    Tracked* address = source.get();

    TrackedPtr target(std::move(source));
    check_eq(target.get(), address, "the move keeps the pointer");
    check(!static_cast<bool>(source), "the moved-from pointer is null");
    check_eq(source.get(), nullptr, "a moved-from pointer reports null");
    check_eq(Tracked::live, 1, "a move allocates and frees nothing");
}

void test_reset_deletes_the_old_object() {
    {
        TrackedPtr pointer(new Tracked);
        const Tracked* first = pointer.get();
        Tracked* second = new Tracked;

        pointer.reset(second);
        check_eq(pointer.get(), second, "reset stored the new pointer");
        check(pointer.get() != first, "the old object is gone");
        check_eq(Tracked::live, 1, "reset freed exactly the old object");

        pointer.reset();  // deletes and clears
        check_eq(pointer.get(), nullptr, "reset() with no argument clears the pointer");
        check_eq(Tracked::live, 0, "the object was deleted");
    }
    check_eq(Tracked::live, 0, "no leak");
}

void test_self_move_is_safe() {
    TrackedPtr pointer(new Tracked);
    Tracked* const address = pointer.get();

    // why an alias: `pointer = std::move(pointer)` is `-Wself-move` territory in GCC.
    TrackedPtr& alias = pointer;
    pointer = std::move(alias);
    check_eq(pointer.get(), address, "self-move kept the pointer");
    check_eq(Tracked::live, 1, "self-move deleted nothing");

    // `reset(get())` is *not* guarded -- it would delete the pointer it stores. That matches
    // std::unique_ptr, and the README documents it rather than pretending otherwise.
}

void test_release_gives_up_ownership() {
    Tracked* raw = nullptr;
    {
        TrackedPtr pointer(new Tracked);
        raw = pointer.release();
        check_eq(pointer.get(), nullptr, "release nulls the pointer");
        check_eq(Tracked::live, 1, "release does not delete");
    }
    check_eq(Tracked::live, 1, "the object outlives the pointer -- the caller owns it now");
    delete raw;
    check_eq(Tracked::live, 0, "the caller deleted it");
}

void test_nullptr_assignment_and_vector_of_owners() {
    TrackedPtr pointer(new Tracked);
    pointer = nullptr;
    check(!static_cast<bool>(pointer), "assigning nullptr clears the pointer");
    check_eq(Tracked::live, 0, "and deletes the object");

    {
        std::vector<IntPtr> owners;
        for (int i = 0; i < 5; ++i) {
            owners.emplace_back(new int{i});
        }
        check_eq(owners.size(), std::size_t{5}, "ownership moves into the vector");
        check_eq(*owners[3], 3, "the values survived relocation");
    }
    // Vector growth relocates the pointers; the ints themselves were never copied.
}

int run_tests() {
    test_destructor_deletes_once();
    test_operator_star_and_arrow_reach_the_object();
    test_move_transfers_and_nulls_the_source();
    test_reset_deletes_the_old_object();
    test_self_move_is_safe();
    test_release_gives_up_ownership();
    test_nullptr_assignment_and_vector_of_owners();
    check_eq(Tracked::live, 0, "the suite leaks nothing");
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

    {
        ladder::UniquePtr<Tracked> first(new Tracked);
        ladder::UniquePtr<Tracked> second = std::move(first);
        std::printf("live objects after the move: %d, source null: %d\n", Tracked::live,
                    first.get() == nullptr ? 1 : 0);
    }
    std::printf("live objects after the scope: %d\n", Tracked::live);
    return status;
}
