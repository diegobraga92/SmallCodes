/// @file
/// A `std::vector`-like dynamic array: contiguous, amortised O(1) `push_back`, geometric
/// growth, and the strong exception guarantee on reallocation.
///
/// The four decisions that make this more than "new[] plus a size":
///
/// * **Capacity is separate from size.** Elements are constructed in raw storage, so
///   `capacity()` can exceed `size()` without any objects existing in the gap. Growing must
///   therefore not use `new T[n]` -- that would default-construct elements nobody asked for.
/// * **Growth is geometric (2x).** Linear growth is O(n) per push and O(n^2) to fill; doubling
///   gives amortised O(1), which the reallocation-count test asserts.
/// * **Relocation moves when the move cannot throw, and copies otherwise.** This is exactly the
///   rule `std::vector` uses; with a throwing move, moving elements mid-growth and then failing
///   would leave the old buffer half-moved-from -- the strong guarantee would be gone.
/// * **A failed growth frees the partial buffer and leaves `*this` untouched.** The relocated
///   prefix is destroyed, the new buffer released, and the exception propagates: the vector
///   still holds its original elements, still has its original capacity.
///
/// One deliberate extra: `push_back(v[0])` -- an argument aliasing an element that growth is
/// about to relocate -- is handled by copying the argument first. Without that, the value would
/// be read after the element had already been moved out of.

#include <cstddef>
#include <cstdio>
#include <iterator>
#include <memory>
#include <stdexcept>
#include <string_view>
#include <type_traits>
#include <utility>

namespace ladder {

/// A contiguous, growable array of `T`.
template <class T>
class VectorLite {
public:
    using value_type = T;
    using iterator = T*;
    using const_iterator = const T*;

    /// Empty, no allocation.
    VectorLite() noexcept = default;

    /// `count` value-initialised elements.
    explicit VectorLite(std::size_t count) { resize_default(count); }

    /// Destroys the elements and releases the buffer.
    ~VectorLite() { release(); }

    /// Deep copy.
    VectorLite(const VectorLite& other) {
        reserve_exact(other.size_);
        for (std::size_t index = 0; index < other.size_; ++index) {
            std::construct_at(buffer_ + index, other.buffer_[index]);
            ++size_;
        }
    }

    /// Copy assignment: copy-and-swap, so a failed copy leaves `*this` untouched.
    VectorLite& operator=(const VectorLite& other) {
        if (this != &other) {
            VectorLite copy(other);
            swap(copy);
        }
        return *this;
    }

    /// Steals the other buffer.
    VectorLite(VectorLite&& other) noexcept
        : buffer_(std::exchange(other.buffer_, nullptr)),
          size_(std::exchange(other.size_, 0)),
          capacity_(std::exchange(other.capacity_, 0)) {}

    /// Destroys what we hold, then steals.
    VectorLite& operator=(VectorLite&& other) noexcept {
        if (this != &other) {
            release();
            buffer_ = std::exchange(other.buffer_, nullptr);
            size_ = std::exchange(other.size_, 0);
            capacity_ = std::exchange(other.capacity_, 0);
        }
        return *this;
    }

    /// Appends a copy, growing if needed.
    void push_back(const T& value) {
        if (needs_growth() && aliases_element(value)) {
            // why: growth relocates the element `value` refers to, so it must be copied out
            // *before* the buffer moves -- `v.push_back(v[0])` has to keep the old value.
            const T copy(value);
            append_from(copy);
        } else {
            append_from(value);
        }
    }

    /// Appends by move, growing if needed.
    void push_back(T&& value) { append_from(std::move(value)); }

    /// Constructs in place, growing if needed.
    template <class... Args>
    T& emplace_back(Args&&... args) {
        if (size_ == capacity_) {
            reserve(next_capacity());
        }
        std::construct_at(buffer_ + size_, std::forward<Args>(args)...);
        return buffer_[size_++];
    }

    /// Destroys the last element; a no-op when empty.
    void pop_back() noexcept {
        if (size_ > 0) {
            --size_;
            std::destroy_at(buffer_ + size_);
        }
    }

    /// Ensures room for at least `requested` elements. Never shrinks.
    void reserve(std::size_t requested) {
        if (requested <= capacity_) {
            return;
        }
        allocate_and_relocate(requested);
    }

    /// Destroys all elements, keeping the buffer for reuse.
    void clear() noexcept {
        std::destroy_n(buffer_, size_);
        size_ = 0;
    }

    /// Exchanges contents with `other` without allocating.
    void swap(VectorLite& other) noexcept {
        std::swap(buffer_, other.buffer_);
        std::swap(size_, other.size_);
        std::swap(capacity_, other.capacity_);
    }

    [[nodiscard]] T& operator[](std::size_t index) noexcept { return buffer_[index]; }
    [[nodiscard]] const T& operator[](std::size_t index) const noexcept {
        return buffer_[index];
    }

    /// Bounds-checked access.
    [[nodiscard]] T& at(std::size_t index) {
        if (index >= size_) {
            throw std::out_of_range("VectorLite::at: index >= size()");
        }
        return buffer_[index];
    }

    [[nodiscard]] T& front() noexcept { return buffer_[0]; }
    [[nodiscard]] T& back() noexcept { return buffer_[size_ - 1]; }
    [[nodiscard]] const T& front() const noexcept { return buffer_[0]; }
    [[nodiscard]] const T& back() const noexcept { return buffer_[size_ - 1]; }

    [[nodiscard]] T* data() noexcept { return buffer_; }
    [[nodiscard]] const T* data() const noexcept { return buffer_; }
    [[nodiscard]] std::size_t size() const noexcept { return size_; }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }
    [[nodiscard]] bool empty() const noexcept { return size_ == 0; }

    [[nodiscard]] iterator begin() noexcept { return buffer_; }
    [[nodiscard]] iterator end() noexcept { return buffer_ + size_; }
    [[nodiscard]] const_iterator begin() const noexcept { return buffer_; }
    [[nodiscard]] const_iterator end() const noexcept { return buffer_ + size_; }

    /// Buffer allocations so far -- the growth counter the tests read.
    static int allocations() noexcept { return allocations_; }
    /// Relocations (moves *and* copies) performed while growing.
    static int relocations() noexcept { return relocations_; }
    /// Resets both counters (tests only).
    static void reset_counters() noexcept {
        allocations_ = 0;
        relocations_ = 0;
    }

private:
    [[nodiscard]] bool needs_growth() const noexcept { return size_ == capacity_; }

    [[nodiscard]] std::size_t next_capacity() const noexcept {
        // why 1 for an empty vector: doubling zero stays zero, and the first push must fit.
        return capacity_ == 0 ? std::size_t{1} : capacity_ * 2;
    }

    /// Whether `value` lives inside our own buffer -- the `push_back(v[0])` case.
    [[nodiscard]] bool aliases_element(const T& value) const noexcept {
        if (buffer_ == nullptr) {
            return false;
        }
        const auto* address = reinterpret_cast<const char*>(std::addressof(value));
        const auto* first = reinterpret_cast<const char*>(buffer_);
        const auto* last = first + size_ * sizeof(T);
        return address >= first && address < last;
    }

    template <class U>
    void append_from(U&& value) {
        if (size_ == capacity_) {
            reserve(next_capacity());
        }
        std::construct_at(buffer_ + size_, std::forward<U>(value));
        ++size_;
    }

    /// Count constructor: default-constructs one at a time, so a throwing constructor leaves
    /// nothing behind.
    void resize_default(std::size_t count) {
        if (count == 0) {
            return;
        }
        reserve_exact(count);
        for (; size_ < count; ++size_) {
            std::construct_at(buffer_ + size_);
        }
    }

    /// Allocates exactly `requested` slots, without relocating (copy constructor path).
    void reserve_exact(std::size_t requested) {
        if (requested <= capacity_) {
            return;
        }
        T* fresh = allocate(requested);
        std::destroy_n(buffer_, size_);
        deallocate(buffer_, capacity_);
        buffer_ = fresh;
        capacity_ = requested;
    }

    /// Allocates `requested` slots and relocates the live elements into them.
    void allocate_and_relocate(std::size_t requested) {
        T* fresh = allocate(requested);
        std::size_t built = 0;
        try {
            for (; built < size_; ++built) {
                relocate(fresh + built, buffer_ + built);
                ++relocations_;
            }
        } catch (...) {
            // why this is the strong guarantee: the half-built prefix is destroyed and the new
            // buffer freed, so buffer_/size_/capacity_ still describe the original elements.
            std::destroy_n(fresh, built);
            deallocate(fresh, requested);
            throw;
        }
        std::destroy_n(buffer_, size_);
        deallocate(buffer_, capacity_);
        buffer_ = fresh;
        capacity_ = requested;
    }

    /// Moves when that cannot throw, copies otherwise.
    static void relocate(T* destination, T* source) {
        if constexpr (std::is_nothrow_move_constructible_v<T>) {
            std::construct_at(destination, std::move(*source));
        } else {
            std::construct_at(destination, *source);
        }
    }

    static T* allocate(std::size_t count) {
        ++allocations_;
        return std::allocator<T>{}.allocate(count);
    }

    static void deallocate(T* buffer, std::size_t count) noexcept {
        if (buffer != nullptr) {
            std::allocator<T>{}.deallocate(buffer, count);
        }
    }

    void release() noexcept {
        std::destroy_n(buffer_, size_);
        deallocate(buffer_, capacity_);
        buffer_ = nullptr;
        size_ = 0;
        capacity_ = 0;
    }

    T* buffer_ = nullptr;
    std::size_t size_ = 0;
    std::size_t capacity_ = 0;
    static inline int allocations_ = 0;
    static inline int relocations_ = 0;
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

/// Counts live instances, so `clear()` and the destructor can be observed.
struct Tracked {
    static inline int live = 0;
    int value = 0;

    Tracked() { ++live; }
    explicit Tracked(int v) : value(v) { ++live; }
    Tracked(const Tracked& other) : value(other.value) { ++live; }
    Tracked(Tracked&& other) noexcept : value(other.value) { ++live; }
    Tracked& operator=(const Tracked&) = default;
    Tracked& operator=(Tracked&&) = default;
    ~Tracked() { --live; }
};

/// A type whose relocation can fail: the copy *and* the move constructor throw once the
/// shared budget runs out. Because the move is not `noexcept`, growth must copy -- and the
/// copy is what the failing-growth test makes explode.
struct Fragile {
    /// -1 disables the budget; otherwise the next construction with a zero budget throws.
    static inline int budget = -1;
    int value = 0;

    Fragile() = default;
    explicit Fragile(int v) : value(v) {}
    Fragile(const Fragile& other) : value(other.value) { charge("copy"); }
    Fragile(Fragile&& other) : value(other.value) { charge("move"); }  // not noexcept on purpose
    Fragile& operator=(const Fragile&) = default;
    Fragile& operator=(Fragile&&) = default;

private:
    static void charge(const char* what) {
        if (budget < 0) {
            return;
        }
        if (budget-- == 0) {
            throw std::runtime_error(std::string_view(what) == "copy"
                                         ? "Fragile: copy budget exhausted"
                                         : "Fragile: move budget exhausted");
        }
    }
};

// The container is move-cheap whatever `T` is: its move only swaps three words.
static_assert(std::is_nothrow_move_constructible_v<ladder::VectorLite<int>>);
static_assert(std::is_nothrow_move_assignable_v<ladder::VectorLite<int>>);
static_assert(std::is_copy_constructible_v<ladder::VectorLite<int>>);
// ... and relocating a `Fragile` therefore copies, which is what the failing-growth test needs.
static_assert(!std::is_nothrow_move_constructible_v<Fragile>);

void test_empty_vector_allocates_nothing() {
    ladder::VectorLite<int>::reset_counters();
    const ladder::VectorLite<int> empty;
    check(empty.empty(), "a default vector is empty");
    check_eq(empty.size(), std::size_t{0}, "size is zero");
    check_eq(empty.capacity(), std::size_t{0}, "capacity is zero");
    check(empty.data() == nullptr, "no buffer was allocated");
    check_eq(ladder::VectorLite<int>::allocations(), 0, "the default constructor allocates nothing");
    check(empty.begin() == empty.end(), "begin() == end() when empty");
}

void test_push_back_grows_geometrically() {
    ladder::VectorLite<int>::reset_counters();
    ladder::VectorLite<int> values;
    for (int i = 0; i < 1000; ++i) {
        values.push_back(i);
    }

    check_eq(values.size(), std::size_t{1000}, "all 1000 elements are there");
    check_eq(values.capacity(), std::size_t{1024}, "capacity doubled: 1, 2, 4, ..., 1024");
    // Doubling means one allocation per power of two, so log2(1024)+1 = 11 -- not 1000.
    check_eq(ladder::VectorLite<int>::allocations(), 11, "geometric growth, not one per push");
    check_eq(values.front(), 0, "the first element survived every relocation");
    check_eq(values.back(), 999, "the last element is the last push");
    check(values.capacity() - values.size() < values.size(), "capacity stays within 2x of size");
}

void test_iterators_walk_the_live_elements() {
    ladder::VectorLite<int> values;
    for (int i = 1; i <= 5; ++i) {
        values.push_back(i);
    }

    int sum = 0;
    for (int value : values) {
        sum += value;
    }
    check_eq(sum, 15, "range-for visited every element exactly once");
    check_eq(std::distance(values.begin(), values.end()), 5L, "begin()/end() span size()");

    const ladder::VectorLite<int>& view = values;
    check_eq(*view.begin(), 1, "const begin() works");
    check_eq(view.end() - view.begin(), 5L, "the pointers are contiguous");
    check(values.data() + values.size() == values.end(), "end() is data() + size()");
}

void test_at_throws_past_the_end() {
    ladder::VectorLite<int> values;
    values.push_back(1);
    values.push_back(2);

    bool threw = false;
    try {
        static_cast<void>(values.at(2));  // size() is one past the end; `at` must catch it
    } catch (const std::out_of_range&) {
        threw = true;
    }
    check(threw, "at(size()) must throw std::out_of_range");

    ladder::VectorLite<int> empty;
    threw = false;
    try {
        static_cast<void>(empty.at(0));
    } catch (const std::out_of_range&) {
        threw = true;
    }
    check(threw, "any index into an empty vector throws");
    check_eq(values.at(1), 2, "at() returns the element when in range");
}

void test_copy_is_deep_and_independent() {
    ladder::VectorLite<Tracked> original;
    original.emplace_back(7);

    ladder::VectorLite<Tracked> copy(original);
    check_eq(copy.size(), std::size_t{1}, "the copy has the same size");
    check(copy.data() != original.data(), "the copy owns a different buffer");
    copy[0].value = 9;
    check_eq(original[0].value, 7, "writing the copy leaves the original alone");
    check_eq(Tracked::live, 2, "both elements are alive");
}

void test_move_steals_the_buffer() {
    ladder::VectorLite<Tracked> source;
    for (int i = 0; i < 3; ++i) {
        source.emplace_back(i);
    }
    const Tracked* address = source.data();
    const std::size_t capacity = source.capacity();

    ladder::VectorLite<Tracked> moved(std::move(source));

    check(moved.data() == address, "the move stole the buffer, it did not copy");
    check_eq(moved.capacity(), capacity, "capacity travelled too");
    check_eq(moved.size(), std::size_t{3}, "the elements travelled");
    check(source.empty(), "the moved-from vector is empty");
    check(source.data() == nullptr, "and owns nothing");
    check_eq(Tracked::live, 3, "a move creates no new elements");
}

void test_copy_and_move_assignment() {
    ladder::VectorLite<Tracked> target;
    target.emplace_back(1);
    {
        ladder::VectorLite<Tracked> source;
        source.emplace_back(5);
        source.emplace_back(6);
        target = source;
        check_eq(target.size(), std::size_t{2}, "copy assignment took the source size");
    }
    check_eq(Tracked::live, 2, "the element the target used to hold was destroyed");
    check_eq(target[0].value, 5, "the contents came across");

    ladder::VectorLite<Tracked>& alias = target;  // an alias, so no `-Wself-assign` warning
    target = alias;
    check_eq(target.size(), std::size_t{2}, "self-assignment preserved the size");
    check_eq(target[1].value, 6, "self-assignment preserved the contents");

    ladder::VectorLite<Tracked> source;
    source.emplace_back(8);
    target = std::move(source);
    check_eq(target.size(), std::size_t{1}, "move assignment took the source size");
    check_eq(Tracked::live, 1, "move assignment freed the target's old elements");
    check(source.empty(), "the move-assignment source is empty");
}

void test_clear_destroys_the_elements_and_keeps_the_buffer() {
    {
        ladder::VectorLite<Tracked> values;
        for (int i = 0; i < 3; ++i) {
            values.emplace_back(i);
        }
        check_eq(Tracked::live, 3, "three live elements");

        const std::size_t capacity = values.capacity();
        const Tracked* address = values.data();
        values.clear();
        check_eq(Tracked::live, 0, "clear() destroyed every element");
        check_eq(values.size(), std::size_t{0}, "size is zero after clear()");
        check_eq(values.capacity(), capacity, "the buffer is kept for reuse");
        check(values.data() == address, "the buffer was not reallocated");

        values.emplace_back(7);
        check_eq(values.capacity(), capacity, "reuse needed no allocation");
        check_eq(Tracked::live, 1, "one live element again");
    }
    check_eq(Tracked::live, 0, "~VectorLite destroyed the remaining element");
}

void test_pop_back_shrinks_without_freeing() {
    ladder::VectorLite<Tracked> values;
    for (int i = 0; i < 2; ++i) {
        values.emplace_back(i);
    }
    const std::size_t capacity = values.capacity();

    values.pop_back();
    check_eq(values.size(), std::size_t{1}, "pop_back dropped one element");
    check_eq(Tracked::live, 1, "and destroyed it");
    check_eq(values.capacity(), capacity, "capacity never shrinks");

    values.pop_back();
    values.pop_back();  // a no-op here: we chose to guard it rather than declare it UB
    check(values.empty(), "popping an empty vector is harmless here");
}

void test_push_back_of_an_own_element_survives_growth() {
    ladder::VectorLite<int> values;
    for (int i = 0; i < 4; ++i) {
        values.push_back(i);
    }
    check_eq(values.size(), values.capacity(), "the buffer is full, so the next push grows");

    values.push_back(values.front());  // aliases values[0], which the growth relocates

    check_eq(values.size(), std::size_t{5}, "the push appended");
    check_eq(values[0], 0, "the source element survived the relocation");
    check_eq(values[4], 0, "the appended copy kept the value it aliased");
}

void test_failed_growth_leaves_the_vector_intact() {
    ladder::VectorLite<Fragile> values;
    for (int i = 0; i < 4; ++i) {
        values.emplace_back(i);
    }
    const std::size_t size_before = values.size();
    const std::size_t capacity_before = values.capacity();

    Fragile::budget = 2;  // the third relocation throws
    bool threw = false;
    try {
        values.push_back(Fragile{99});
    } catch (const std::runtime_error&) {
        threw = true;
    }
    Fragile::budget = -1;

    check(threw, "the throwing copy propagated out of push_back");
    check_eq(values.size(), size_before, "the size is unchanged");
    check_eq(values.capacity(), capacity_before, "the capacity is unchanged");
    check_eq(values[0].value, 0, "the first element is intact");
    check_eq(values[3].value, 3, "the last element is intact");

    values.push_back(Fragile{99});  // and the vector is still usable
    check_eq(values.size(), std::size_t{5}, "a later push succeeds once the budget is spent");
}

int run_tests() {
    test_empty_vector_allocates_nothing();
    test_push_back_grows_geometrically();
    test_iterators_walk_the_live_elements();
    test_at_throws_past_the_end();
    test_copy_is_deep_and_independent();
    test_move_steals_the_buffer();
    test_copy_and_move_assignment();
    test_clear_destroys_the_elements_and_keeps_the_buffer();
    test_pop_back_shrinks_without_freeing();
    test_push_back_of_an_own_element_survives_growth();
    test_failed_growth_leaves_the_vector_intact();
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

    ladder::VectorLite<int> values;
    for (int i = 0; i < 5; ++i) {
        values.push_back(i * i);
    }
    ladder::VectorLite<int> copy = values;
    ladder::VectorLite<int> moved = std::move(values);
    std::printf(
        "size=%zu capacity=%zu front=%d back=%d copy[2]=%d moved[2]=%d source_empty=%d\n",
        moved.size(), moved.capacity(), moved.front(), moved.back(), copy[2], moved[2],
        values.empty() ? 1 : 0);
    return status;
}
