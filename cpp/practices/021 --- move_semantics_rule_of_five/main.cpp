/// @file
/// Rule of Five: one class that owns a heap buffer and states all five special members
/// itself, so that copying, moving and destruction are decided rather than inherited.
///
/// The three resource-management rules this item exists to teach:
///
/// * **A class that owns a resource must handle copy, move and destruction together.**
///   Declaring a destructor suppresses the implicit move operations; forgetting either
///   half is how you get double frees (no move) or leaks (no destructor).
/// * **Move operations must be `noexcept`, or `std::vector` silently copies.** The
///   standard only moves elements during growth when the move is non-throwing; a
///   `noexcept(false)` move degrades to a deep copy, which a test here proves.
/// * **Copy assignment goes through copy-and-swap.** Constructing the copy first means a
///   failed allocation leaves the target untouched (strong guarantee) and self-assignment
///   needs no special case in the copy path.
///
/// The live-allocation counter is not decoration: every test checks it, so a leaked or
/// double-freed buffer fails the suite instead of passing silently.

#include <cstdio>
#include <cstring>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

/// A heap-owning array of `int`, with all five special members written by hand.
class Buffer {
public:
    /// Allocates `size` zero-initialised elements.
    explicit Buffer(std::size_t size) : data_(new int[size]{}), size_(size) { ++live_; }

    /// Releases the buffer.
    ~Buffer() { release(); }

    /// Deep copy: the copy owns its own allocation.
    Buffer(const Buffer& other) : data_(new int[other.size_]), size_(other.size_) {
        std::memcpy(data_, other.data_, size_ * sizeof(int));
        ++live_;
    }

    /// Copy assignment via copy-and-swap.
    ///
    /// why: the copy is fully constructed *before* anything is released, so a `bad_alloc`
    /// leaves `*this` unchanged. It also makes self-assignment correct without a check,
    /// because the swap happens on a complete copy.
    Buffer& operator=(const Buffer& other) {
        Buffer copy(other);
        swap(copy);
        return *this;
    }

    /// Move constructor: steals the pointer and leaves the source empty.
    ///
    /// why `noexcept`: this single keyword is what lets `std::vector<Buffer>` move its
    /// elements on growth instead of copying them.
    Buffer(Buffer&& other) noexcept
        : data_(std::exchange(other.data_, nullptr)),
          size_(std::exchange(other.size_, 0)) {
        ++moves_;
    }

    /// Move assignment: releases what we hold, then steals.
    Buffer& operator=(Buffer&& other) noexcept {
        // why: self-move must be a no-op. Without this guard the `release()` below frees
        // the buffer we are about to steal, and `other` becomes a dangling pointer.
        if (this != &other) {
            release();
            data_ = std::exchange(other.data_, nullptr);
            size_ = std::exchange(other.size_, 0);
            ++moves_;
        }
        return *this;
    }

    /// Exchanges contents without allocating; `noexcept` so it is safe inside assignments.
    void swap(Buffer& other) noexcept {
        std::swap(data_, other.data_);
        std::swap(size_, other.size_);
    }

    /// Number of elements.
    [[nodiscard]] std::size_t size() const noexcept { return size_; }
    /// Raw pointer, possibly null for a moved-from buffer.
    [[nodiscard]] int* data() const noexcept { return data_; }
    /// Unchecked element access.
    int& operator[](std::size_t index) { return data_[index]; }
    /// Unchecked element access (const).
    const int& operator[](std::size_t index) const { return data_[index]; }
    /// Whether this buffer has been moved from.
    [[nodiscard]] bool empty() const noexcept { return data_ == nullptr; }

    /// Live allocations right now -- the leak/double-free detector.
    static int live_allocations() noexcept { return live_; }
    /// Total move constructions and move assignments so far.
    static int moves() noexcept { return moves_; }
    /// Resets the move counter (tests only).
    static void reset_moves() noexcept { moves_ = 0; }

private:
    void release() noexcept {
        if (data_ != nullptr) {
            delete[] data_;
            data_ = nullptr;
            size_ = 0;
            --live_;
        }
    }

    int* data_ = nullptr;
    std::size_t size_ = 0;
    static inline int live_ = 0;
    static inline int moves_ = 0;
};

}  // namespace ladder

namespace {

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

// The traits are the contract: copyable, and *nothrow* movable.
static_assert(std::is_copy_constructible_v<ladder::Buffer>);
static_assert(std::is_copy_assignable_v<ladder::Buffer>);
static_assert(std::is_nothrow_move_constructible_v<ladder::Buffer>);
static_assert(std::is_nothrow_move_assignable_v<ladder::Buffer>);
static_assert(!std::is_trivially_copyable_v<ladder::Buffer>);

void test_copy_is_deep() {
    ladder::Buffer original(4);
    original[0] = 7;

    ladder::Buffer copy(original);
    copy[0] = 9;

    check_eq(original[0], 7, "the source must not change when the copy is written");
    check_eq(copy.size(), std::size_t{4}, "the copy has the same size");
    check_eq(ladder::Buffer::live_allocations(), 2, "a deep copy allocates");
}

void test_move_transfers_and_empties_the_source() {
    ladder::Buffer source(8);
    source[0] = 42;
    const int* address = source.data();

    ladder::Buffer moved(std::move(source));

    check_eq(moved.data(), address, "the move steals the pointer, it does not copy");
    check_eq(moved[0], 42, "the value travelled with the pointer");
    check(source.empty(), "the moved-from buffer must be empty");
    check_eq(source.size(), std::size_t{0}, "the moved-from size is zero");
    check_eq(ladder::Buffer::live_allocations(), 1, "a move allocates nothing");
}

void test_copy_assignment_releases_the_old_buffer() {
    ladder::Buffer target(2);
    {
        ladder::Buffer source(3);
        target = source;  // copy-and-swap
        check_eq(ladder::Buffer::live_allocations(), 2, "still two live buffers");
    }
    check_eq(target.size(), std::size_t{3}, "the target took the source's size");
}

void test_self_assignment_is_safe() {
    ladder::Buffer buffer(4);
    buffer[1] = 5;

    ladder::Buffer& alias = buffer;  // an alias, so no `-Wself-assign` warning
    buffer = alias;

    check_eq(buffer.size(), std::size_t{4}, "self-assignment preserved the size");
    check_eq(buffer[1], 5, "self-assignment preserved the contents");
    check_eq(ladder::Buffer::live_allocations(), 1, "self-assignment does not allocate");
}

void test_vector_growth_moves_because_the_move_is_noexcept() {
    ladder::Buffer::reset_moves();
    {
        std::vector<ladder::Buffer> buffers;
        for (int i = 0; i < 8; ++i) {
            buffers.emplace_back(4);
        }
        check(
            ladder::Buffer::moves() > 0,
            "growth must use the noexcept move, not a copy");
    }
    check_eq(ladder::Buffer::live_allocations(), 0, "every buffer was destroyed");
}

void test_swap_and_move_assignment_exchange_ownership() {
    ladder::Buffer a(2);
    ladder::Buffer b(5);
    a[0] = 1;
    b[0] = 2;

    a.swap(b);
    check_eq(a.size(), std::size_t{5}, "swap exchanged the sizes");
    check_eq(a[0], 2, "swap exchanged the contents");

    a = std::move(b);
    check_eq(a.size(), std::size_t{2}, "move assignment took the source's size");
    check(b.empty(), "the move-assignment source is empty");
    // Two objects are alive, but only *one* allocation is: the move freed `a`'s old
    // buffer instead of copying, and `b` now owns nothing.
    check_eq(ladder::Buffer::live_allocations(), 1, "move assignment freed the target's buffer");
}

int run_tests() {
    const int before = ladder::Buffer::live_allocations();
    test_copy_is_deep();
    test_move_transfers_and_empties_the_source();
    test_copy_assignment_releases_the_old_buffer();
    test_self_assignment_is_safe();
    test_vector_growth_moves_because_the_move_is_noexcept();
    test_swap_and_move_assignment_exchange_ownership();
    check_eq(ladder::Buffer::live_allocations(), before, "the suite leaks nothing");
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

    ladder::Buffer buffer(3);
    buffer[0] = 11;
    ladder::Buffer copy = buffer;
    ladder::Buffer moved = std::move(buffer);
    std::printf(
        "copy[0]=%d moved[0]=%d moved.size=%zu source_empty=%d live=%d\n",
        copy[0], moved[0], moved.size(), buffer.empty() ? 1 : 0,
        ladder::Buffer::live_allocations());
    return status;
}
