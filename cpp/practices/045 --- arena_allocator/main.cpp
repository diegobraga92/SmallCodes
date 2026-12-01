/// @file
/// An arena (bump) allocator, a fixed-block pool, and the STL adapter that shows exactly what an arena
/// costs when it is used behind a container that expects to free.
///
/// * **An arena trades `free` for speed.** `allocate` moves an offset; there is no `delete`, no metadata
///   per block, and no fragmentation *within* the arena. `reset()` or `rewind(mark)` is the only way to
///   give memory back, which is why arenas fit "build a tree / a response / a frame, then throw it all
///   away" and not much else.
/// * **Alignment is the whole difficulty.** A bump allocator that rounds to `alignof(std::max_align_t)`
///   is *usually* right, which is worse than being wrong: `alignas(64)` types silently land on an 8-byte
///   boundary and every access is undefined behaviour. `allocate(bytes, alignment)` rounds the *address*,
///   not the size, and the over-aligned test is what proves it.
/// * **Overflow returns `nullptr`; it does not wrap.** `offset_ + padding + bytes > capacity` must be
///   checked *before* the addition is stored, and the arithmetic has to be done in `size_t` without
///   overflowing: the comparison is written as `needed > capacity - offset` for that reason.
/// * **`mark()`/`rewind()` is the scoped version of `reset()`.** A frame allocator resets per iteration;
///   a parser wants to unwind one production's allocations and keep the rest. The mark is an offset, so it
///   is trivially copyable, and `rewind` refuses a mark that is not in the past instead of corrupting the
///   arena.
/// * **An arena does not own lifetimes.** `reset()` frees the whole buffer without running a single
///   destructor, so a `std::string` created in an arena leaks its heap buffer. `create<T>` placement-news
///   and the caller must `std::destroy_at`; the test counts destructor calls and expects zero.
/// * **A pool bounds fragmentation instead of removing it.** Fixed-size blocks plus an intrusive free list
///   give O(1) `allocate`/`deallocate` with no metadata and no fragmentation, at the price of one size per
///   pool. Exhaustion is `nullptr`, not a slow path: growing a pool in place would move every live block.
/// * **An arena behind `std::vector` grows by doubling and never reclaims.** `ArenaAllocator::deallocate`
///   is a no-op because there is nothing to reclaim until `reset()`, so five `push_back`s consume
///   `1 + 2 + 4 + 8 = 15` slots, not 5. That is the honest cost of the adapter, measured by a test rather
///   than glossed over — and the reason `reserve()` matters ten times more in an arena.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

class Arena {
public:
    explicit Arena(std::size_t bytes) : buffer_(bytes) {}

    /// Bumps the offset to `alignment` and returns the slot, or `nullptr` when it does not fit.
    [[nodiscard]] std::byte* allocate(std::size_t bytes, std::size_t alignment = alignof(std::max_align_t)) {
        if (alignment == 0 || (alignment & (alignment - 1)) != 0) {
            throw std::invalid_argument("alignment must be a power of two");
        }
        const auto base = reinterpret_cast<std::uintptr_t>(buffer_.data());
        const auto current = base + offset_;
        const auto aligned = (current + (alignment - 1)) & ~(static_cast<std::uintptr_t>(alignment) - 1);
        const std::size_t padding = static_cast<std::size_t>(aligned - current);
        // `capacity - offset_` first, so `padding + bytes` cannot overflow its way to a small number.
        if (padding + bytes > buffer_.size() - offset_) return nullptr;
        offset_ += padding + bytes;
        return buffer_.data() + (offset_ - bytes);
    }

    /// Constructs a `T` in the arena. Returns `nullptr` when the arena is full; the caller owns the
    /// destructor call, because the arena only owns the bytes.
    template <class T, class... Args>
    [[nodiscard]] T* create(Args&&... args) {
        std::byte* slot = allocate(sizeof(T), alignof(T));
        if (slot == nullptr) return nullptr;
        return std::construct_at(reinterpret_cast<T*>(slot), std::forward<Args>(args)...);
    }

    [[nodiscard]] std::size_t mark() const noexcept { return offset_; }

    /// Unwinds to a mark, which is the only way to reuse arena space before `reset()`.
    void rewind(std::size_t mark) {
        if (mark > offset_) throw std::invalid_argument("a mark is in the future");
        offset_ = mark;
    }

    /// Frees everything at once, destructors included: none of them run. That is the contract.
    void reset() noexcept { offset_ = 0; }

    [[nodiscard]] std::size_t used() const noexcept { return offset_; }
    [[nodiscard]] std::size_t capacity() const noexcept { return buffer_.size(); }
    [[nodiscard]] std::size_t remaining() const noexcept { return buffer_.size() - offset_; }

private:
    std::vector<std::byte> buffer_;
    std::size_t offset_ = 0;
};

/// Fixed-size blocks with an intrusive free list: the first `sizeof(void*)` bytes of a free block hold
/// the pointer to the next free block, so there is no metadata anywhere else.
class Pool {
public:
    Pool(std::size_t block_size, std::size_t block_count)
        : block_size_(block_size < sizeof(void*) ? sizeof(void*) : block_size),
          buffer_(block_size_ * block_count) {
        for (std::size_t i = block_count; i-- > 0;) {
            void* block = buffer_.data() + i * block_size_;
            *static_cast<void**>(block) = free_head_;
            free_head_ = block;
        }
    }

    /// O(1). `nullptr` means the pool is exhausted -- it never grows, because growing would move every
    /// block that is already handed out.
    [[nodiscard]] std::byte* allocate() noexcept {
        if (free_head_ == nullptr) return nullptr;
        void* block = free_head_;
        free_head_ = *static_cast<void**>(block);
        ++in_use_;
        return static_cast<std::byte*>(block);
    }

    /// O(1), and the block is the next one handed out (last freed, first reused).
    void deallocate(std::byte* block) noexcept {
        if (block == nullptr) return;
        *reinterpret_cast<void**>(block) = free_head_;
        free_head_ = block;
        --in_use_;
    }

    [[nodiscard]] std::size_t block_size() const noexcept { return block_size_; }
    [[nodiscard]] std::size_t in_use() const noexcept { return in_use_; }
    [[nodiscard]] std::size_t block_count() const noexcept { return buffer_.size() / block_size_; }

private:
    std::size_t block_size_;
    std::vector<std::byte> buffer_;
    void* free_head_ = nullptr;
    std::size_t in_use_ = 0;
};

/// The STL adapter. `deallocate` is a no-op: an arena cannot take a block back, so a growing container
/// keeps every intermediate buffer until the arena is reset. The equality operators compare the arena
/// pointer, which is what `allocator_traits` uses to decide whether memory can be stolen.
template <class T>
class ArenaAllocator {
public:
    using value_type = T;

    explicit ArenaAllocator(Arena* arena) noexcept : arena_(arena) {}

    template <class U>
    ArenaAllocator(const ArenaAllocator<U>& other) noexcept : arena_(other.arena()) {}

    [[nodiscard]] T* allocate(std::size_t count) {
        std::byte* slot = arena_->allocate(sizeof(T) * count, alignof(T));
        if (slot == nullptr) throw std::bad_alloc();
        return reinterpret_cast<T*>(slot);
    }

    void deallocate(T* /*unused*/, std::size_t /*unused*/) noexcept {}

    [[nodiscard]] Arena* arena() const noexcept { return arena_; }

    template <class U>
    [[nodiscard]] bool operator==(const ArenaAllocator<U>& other) const noexcept {
        return arena_ == other.arena();
    }
    template <class U>
    [[nodiscard]] bool operator!=(const ArenaAllocator<U>& other) const noexcept {
        return !(*this == other);
    }

private:
    Arena* arena_;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::Arena;
using ladder::ArenaAllocator;
using ladder::Pool;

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

/// Sixty-four-byte alignment: the case a `alignof(std::max_align_t)` bump allocator gets wrong.
struct alignas(64) Aligned64 {
    int value;
};

/// Counts live instances, so "`reset()` runs no destructor" is a measurement rather than a claim.
struct Tracked {
    static int alive;
    explicit Tracked(int v) : value(v) { ++alive; }
    ~Tracked() { --alive; }
    Tracked(const Tracked&) = delete;
    Tracked& operator=(const Tracked&) = delete;
    int value;
};
int Tracked::alive = 0;

void test_bump_allocation_is_contiguous() {
    Arena arena(256);

    std::byte* first = arena.allocate(8, 8);
    std::byte* second = arena.allocate(8, 8);

    check(first != nullptr && second != nullptr, "two blocks fit in 256 bytes");
    check_eq(second, first + 8, "the second block starts where the first ended");
    check_eq(arena.used(), std::size_t{16}, "and the offset is the sum of the two");
    check_eq(arena.remaining(), std::size_t{240}, "the rest of the buffer is untouched");
}

void test_over_aligned_allocation_lands_on_its_boundary() {
    Arena arena(512);

    (void)arena.allocate(1, 1);  // knock the offset off any friendly boundary first
    Aligned64* object = arena.create<Aligned64>(7);

    check(object != nullptr, "an over-aligned object fits");
    check_eq(reinterpret_cast<std::uintptr_t>(object) % 64, std::uintptr_t{0},
             "and it sits on a 64-byte boundary, not an 8-byte one");
    check_eq(object->value, 7, "placement new ran the constructor");
    check(arena.used() > 1 + sizeof(Aligned64), "the alignment padding was paid for, and counted");
}

void test_overflow_returns_nullptr_and_does_not_move_the_offset() {
    Arena arena(64);

    check(arena.allocate(64, 1) != nullptr, "the whole buffer fits exactly once");
    check_eq(arena.used(), std::size_t{64}, "and the arena is full");
    check(arena.allocate(1, 1) == nullptr, "one more byte does not fit, and says so");
    check_eq(arena.used(), std::size_t{64}, "a refused allocation does not move the offset");
}

void test_mark_and_rewind_reuses_the_same_addresses() {
    Arena arena(256);

    int* kept = arena.create<int>(1);
    const std::size_t mark = arena.mark();
    double* scratch = arena.create<double>(2.0);

    check(kept != nullptr && scratch != nullptr, "both allocations succeeded");
    arena.rewind(mark);
    check_eq(arena.used(), mark, "the offset is back at the mark");

    double* again = arena.create<double>(3.0);
    check_eq(again, scratch, "the rewound space is handed out at the same address");
    check_eq(*again, 3.0, "with the new value in it");
    check_eq(*kept, 1, "and the allocation before the mark is untouched");
}

void test_reset_returns_the_buffer_without_running_destructors() {
    Tracked::alive = 0;
    Arena arena(512);

    Tracked* first = arena.create<Tracked>(1);
    Tracked* second = arena.create<Tracked>(2);
    check(first != nullptr && second != nullptr, "two tracked objects were constructed");
    check_eq(Tracked::alive, 2, "and both are alive");

    arena.reset();
    check_eq(arena.used(), std::size_t{0}, "reset returns the whole buffer at once");
    check_eq(Tracked::alive, 2, "and runs no destructor: the arena owns bytes, not lifetimes");

    // The two objects above are deliberately abandoned -- that *is* what `reset()` does. The honest use
    // destroys first, which is what the second arena demonstrates.
    Arena second_arena(512);
    Tracked* third = second_arena.create<Tracked>(3);
    third->~Tracked();
    check_eq(Tracked::alive, 2, "destroying explicitly is the caller's job, and it works");
}

void test_pool_reuses_a_freed_block_and_reports_exhaustion() {
    Pool pool(32, 3);

    std::byte* first = pool.allocate();
    std::byte* second = pool.allocate();
    std::byte* third = pool.allocate();

    check(first != nullptr && second != nullptr && third != nullptr, "three blocks of three");
    check_eq(reinterpret_cast<std::uintptr_t>(second) - reinterpret_cast<std::uintptr_t>(first),
             std::uintptr_t{32}, "blocks are exactly one block_size apart");
    check_eq(pool.in_use(), std::size_t{3}, "all three are accounted for");
    check(pool.allocate() == nullptr, "the fourth block is refused rather than grown");

    pool.deallocate(second);
    check_eq(pool.in_use(), std::size_t{2}, "deallocate keeps the count honest");
    check_eq(pool.allocate(), second, "and the freed block is the next one handed out");
    check_eq(pool.in_use(), std::size_t{3}, "back to three in use");
    check(pool.block_size() >= sizeof(void*), "a block is at least wide enough to hold a free-list link");
}

void test_a_vector_in_an_arena_grows_by_doubling_and_never_reclaims() {
    Arena arena(1024);

    std::vector<int, ArenaAllocator<int>> values{ArenaAllocator<int>{&arena}};
    for (int i = 0; i < 5; ++i) values.push_back(i);

    check_eq(values.size(), std::size_t{5}, "five elements arrive");
    check_eq(values[4], 4, "with the values in order");
    // libstdc++ doubles: 1 + 2 + 4 + 8 slots are allocated for five live elements, and the three
    // deallocations are no-ops because an arena cannot take memory back.
    check_eq(arena.used(), std::size_t{15 * sizeof(int)},
             "15 ints of arena space for 5 live ones: doubling never reclaims");
}

void test_alignment_must_be_a_power_of_two() {
    Arena arena(64);
    bool threw = false;
    try {
        (void)arena.allocate(4, 3);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a non-power-of-two alignment is a caller bug, not a suggestion");
}

void test_rewind_rejects_a_mark_in_the_future() {
    Arena arena(64);
    check_eq(arena.mark(), std::size_t{0}, "a fresh arena marks zero");

    (void)arena.allocate(8, 8);
    bool threw = false;
    try {
        arena.rewind(arena.used() + 1);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "rewinding past the end is refused");
    check_eq(arena.used(), std::size_t{8}, "and the offset is untouched");
}

int run_tests() {
    test_bump_allocation_is_contiguous();
    test_over_aligned_allocation_lands_on_its_boundary();
    test_overflow_returns_nullptr_and_does_not_move_the_offset();
    test_mark_and_rewind_reuses_the_same_addresses();
    test_reset_returns_the_buffer_without_running_destructors();
    test_pool_reuses_a_freed_block_and_reports_exhaustion();
    test_a_vector_in_an_arena_grows_by_doubling_and_never_reclaims();
    test_alignment_must_be_a_power_of_two();
    test_rewind_rejects_a_mark_in_the_future();
    return failures == 0 ? 0 : 1;
}

/// The demo prints the two numbers that decide whether an arena is the right tool: how much of the
/// buffer a run consumed, and how much a container behind the adapter wastes.
void demo() {
    std::printf("-- bump allocation in a 256-byte arena --\n");
    Arena arena(256);
    std::printf("  %-24s %6s %6s %10s\n", "step", "used", "free", "address");
    for (int i = 0; i < 4; ++i) {
        std::byte* block = arena.allocate(24, 8);
        std::printf("  %-24s %6zu %6zu %10p\n", "allocate(24, align 8)", arena.used(), arena.remaining(),
                    static_cast<void*>(block));
    }
    const std::size_t mark = arena.mark();
    for (int i = 0; i < 4; ++i) (void)arena.allocate(24, 8);
    std::printf("  %-24s %6zu %6zu\n", "four scratch blocks", arena.used(), arena.remaining());
    arena.rewind(mark);
    std::printf("  %-24s %6zu %6zu\n", "after rewind(mark)", arena.used(), arena.remaining());

    std::printf("\n-- a vector behind the arena adapter --\n");
    std::printf("  %-6s %-9s %-7s %s\n", "size", "capacity", "arena", "slots ever allocated");
    Arena backing(4096);
    std::vector<int, ArenaAllocator<int>> values{ArenaAllocator<int>{&backing}};
    int slots = 0;
    for (int i = 0; i < 9; ++i) {
        const std::size_t before = backing.used();
        values.push_back(i);
        if (backing.used() != before) slots += static_cast<int>(values.capacity());
        std::printf("  %-6zu %-9zu %-7zu %d\n", values.size(), values.capacity(), backing.used(), slots);
    }

    std::printf("\n-- a pool of 3 blocks of 32 bytes --\n");
    Pool pool(32, 3);
    std::byte* a = pool.allocate();
    std::byte* b = pool.allocate();
    std::byte* c = pool.allocate();
    std::printf("  allocate x3 -> %p %p %p (in use %zu)\n", static_cast<void*>(a), static_cast<void*>(b),
                static_cast<void*>(c), pool.in_use());
    std::printf("  allocate x1 -> %p (exhausted, not grown)\n", static_cast<void*>(pool.allocate()));
    pool.deallocate(b);
    std::byte* reused = pool.allocate();  // read it first: printf argument order is unspecified
    std::printf("  free the middle, allocate again -> %p (same block, in use %zu)\n",
                static_cast<void*>(reused), pool.in_use());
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
