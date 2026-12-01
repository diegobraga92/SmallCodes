/// @file
/// A fixed-capacity ring buffer: a queue with no allocation, ever.
///
/// What makes this different from `std::vector` (item 007):
///
/// * **Storage is `std::array<T, N>`, so it is always fully constructed.** All `N` slots exist
///   from construction; pushes assign into them and pops only move `head_`. That is the trade:
///   no allocation and no growth ever, but you pay for `N` constructed objects even when empty,
///   and `N` must be known at compile time.
/// * **The contents are *not* contiguous.** Once `head_` is past the end and wrapped, the
///   logical order is two physical runs. Anything that needs a contiguous view must copy —
///   `first_span()`/`second_span()` expose the two runs, `copy_to()` linearises.
/// * **Full is ambiguous with empty**, since both can have `head_ == tail_`. The size is stored
///   explicitly instead of being inferred from the indices, which is the usual fix.
/// * **Two overflow policies, because there are two honest answers.** `push` rejects the new
///   element (a lossless queue); `force_push` drops the *oldest* (a lossy log). Which one is
///   correct depends on the caller, and the differing return types make the choice explicit.
///
/// Indices use `% N`. For a power-of-two `N` that is a mask, which is why fixed-size ring
/// buffers in audio and networking are almost always sized 2^k -- but plain `%` is correct for
/// every `N`, so the item does not require it.

#include <array>
#include <cstddef>
#include <cstdio>
#include <optional>
#include <span>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

/// A queue backed by exactly `N` slots, with wraparound.
template <class T, std::size_t N>
class RingBuffer {
    static_assert(N > 0, "a ring buffer needs at least one slot");
    // why: pushes assign into an existing slot rather than constructing one, so `T` must be
    // assignable; and `std::array<T, N>` default-constructs every slot up front.
    static_assert(std::is_default_constructible_v<T> && std::is_assignable_v<T&, T>,
                  "RingBuffer reuses its slots: T must be default-constructible and assignable");

public:
    RingBuffer() = default;

    /// Appends `value`. Returns false and changes nothing when the buffer is full.
    bool push(const T& value) {
        if (full()) {
            return false;
        }
        slots_[(head_ + size_) % N] = value;
        ++size_;
        return true;
    }

    /// Appends `value`, dropping the oldest element when full. Returns true when something
    /// was dropped.
    bool force_push(T value) {
        if (full()) {
            // The slot at head_ holds the oldest element; overwriting it and advancing head_
            // makes the new value the newest, with no shifting and no wrap special case.
            slots_[head_] = std::move(value);
            head_ = (head_ + 1) % N;
            ++dropped_;
            return true;
        }
        push(std::move(value));
        return false;
    }

    /// Removes and returns the oldest element.
    std::optional<T> pop() {
        if (empty()) {
            return std::nullopt;
        }
        std::optional<T> oldest = std::move(slots_[head_]);
        head_ = (head_ + 1) % N;
        --size_;
        return oldest;
    }

    /// `index` 0 is the oldest element, `size() - 1` the newest.
    T& operator[](std::size_t index) { return slots_[(head_ + index) % N]; }
    const T& operator[](std::size_t index) const { return slots_[(head_ + index) % N]; }

    T& front() { return (*this)[0]; }
    T& back() { return (*this)[size_ - 1]; }
    const T& front() const { return (*this)[0]; }
    const T& back() const { return (*this)[size_ - 1]; }

    [[nodiscard]] std::size_t size() const noexcept { return size_; }
    [[nodiscard]] static constexpr std::size_t capacity() noexcept { return N; }
    [[nodiscard]] bool empty() const noexcept { return size_ == 0; }
    [[nodiscard]] bool full() const noexcept { return size_ == N; }

    /// Elements dropped by `force_push` since the last `clear()`.
    [[nodiscard]] std::size_t dropped() const noexcept { return dropped_; }

    /// Forgets every element, keeping the slots.
    void clear() noexcept { head_ = 0; size_ = 0; }

    /// The first physical run of live elements (oldest first).
    [[nodiscard]] std::span<T> first_span() {
        const std::size_t run = size_ < N - head_ ? size_ : N - head_;
        return std::span<T>(slots_.data() + head_, run);
    }

    /// The second physical run: only non-empty when the elements wrap past the end.
    [[nodiscard]] std::span<T> second_span() {
        return std::span<T>(slots_.data(), size_ - first_span().size());
    }

    /// Copies the live elements into `out`, oldest first; returns how many were copied.
    /// A short `out` gets a prefix of the logical order -- partial, never a permutation.
    std::size_t copy_to(std::span<T> out) const {
        const std::size_t copied = size_ < out.size() ? size_ : out.size();
        for (std::size_t index = 0; index < copied; ++index) {
            out[index] = (*this)[index];
        }
        return copied;
    }

    /// The raw slots, for tests that want to see where the elements physically live.
    const std::array<T, N>& slots() const noexcept { return slots_; }

private:
    std::array<T, N> slots_{};
    std::size_t head_ = 0;   // physical index of the oldest element
    std::size_t size_ = 0;   // stored explicitly: full and empty share head_ == tail_ otherwise
    std::size_t dropped_ = 0;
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

using Ring = ladder::RingBuffer<int, 4>;

/// Reads the logical order through `operator[]`.
std::vector<int> logical(const Ring& ring) {
    std::vector<int> values;
    for (std::size_t index = 0; index < ring.size(); ++index) {
        values.push_back(ring[index]);
    }
    return values;
}

void test_fifo_order() {
    Ring ring;
    check(ring.empty(), "a fresh ring is empty");
    check(!ring.full(), "and not full");

    check(ring.push(1), "push into an empty ring succeeds");
    ring.push(2);
    ring.push(3);

    check_eq(logical(ring), std::vector<int>({1, 2, 3}), "the logical order is insertion order");
    check_eq(ring.pop(), std::optional<int>(1), "pop returns the oldest");
    check_eq(ring.front(), 2, "front() is the new oldest");
    check_eq(ring.back(), 3, "back() is the newest");
    check_eq(ring.pop(), std::optional<int>(2), "FIFO continues");
    check_eq(ring.pop(), std::optional<int>(3), "and drains");
    check(!ring.pop().has_value(), "popping an empty ring yields no value");
}

void test_full_rejects_and_changes_nothing() {
    Ring ring;
    for (int value = 1; value <= 4; ++value) {
        check(ring.push(value), "the buffer accepts exactly capacity() elements");
    }
    check(ring.full(), "four pushes fill four slots");

    check(!ring.push(99), "a push into a full buffer reports failure");
    check_eq(ring.size(), std::size_t{4}, "and does not change the size");
    check_eq(ring.back(), 4, "nor the newest element");
    check_eq(ring.dropped(), std::size_t{0}, "rejecting is not dropping");

    check_eq(ring.pop(), std::optional<int>(1), "the rejected element never entered the queue");
}

void test_wraparound_keeps_the_order() {
    Ring ring;
    ring.push(1);
    ring.push(2);
    ring.push(3);
    ring.pop();  // head advances
    ring.pop();
    ring.push(4);  // these two wrap past the end of the array
    ring.push(5);

    check_eq(logical(ring), std::vector<int>({3, 4, 5}), "logical order survives the wrap");
    check_eq(ring.size(), std::size_t{3}, "size is unaffected by where the elements sit");

    // The physical layout is what makes this a ring: the elements are no longer in address order.
    const auto& slots = ring.slots();
    check(slots[0] == 4 || slots[0] == 5, "the later elements landed at the start of the array");

    ring.push(6);  // the buffer becomes full again
    check(ring.full(), "full after the wrap");
    check_eq(logical(ring), std::vector<int>({3, 4, 5, 6}), "still in order when full");
}

void test_force_push_drops_the_oldest() {
    Ring ring;
    for (int value = 1; value <= 4; ++value) {
        check(!ring.force_push(value), "force_push only drops when the buffer is full");
    }
    check_eq(ring.size(), std::size_t{4}, "still four elements");

    check(ring.force_push(5), "the fifth element drops the oldest");
    check_eq(ring.dropped(), std::size_t{1}, "the drop was counted");
    check_eq(logical(ring), std::vector<int>({2, 3, 4, 5}), "1 is gone, 5 is at the back");
    check_eq(ring.pop(), std::optional<int>(2), "the queue continues from 2");

    ring.force_push(6);  // the pop above made room, so this one drops nothing
    check_eq(ring.dropped(), std::size_t{1}, "a force_push that fits drops nothing");

    ring.force_push(7);  // full again: 3 is dropped
    check_eq(logical(ring), std::vector<int>({4, 5, 6, 7}), "repeated overwrites keep the newest N");
    check_eq(ring.dropped(), std::size_t{2}, "two elements were dropped in total");
}

void test_spans_expose_the_two_runs() {
    Ring ring;
    ring.push(1);
    ring.push(2);
    ring.push(3);
    ring.pop();
    ring.push(4);  // wraps: the logical order is now split across the end of the array
    ring.push(5);

    const auto first = ring.first_span();
    const auto second = ring.second_span();
    check_eq(first.size() + second.size(), ring.size(), "the two runs cover every element");
    check(!first.empty() && !second.empty(), "this state really is wrapped");

    std::vector<int> concatenated(first.begin(), first.end());
    concatenated.insert(concatenated.end(), second.begin(), second.end());
    check_eq(concatenated, logical(ring), "first_span() then second_span() is the logical order");

    // Each run is physically contiguous, which is the whole point of exposing them: this is what
    // a syscall could write in one go.
    check(first.data() + first.size() == ring.slots().data() + Ring::capacity() ||
              second.empty(),
          "the first run ends at the end of the array");
}

void test_copy_to_linearises() {
    Ring ring;
    for (int value = 1; value <= 4; ++value) {
        ring.push(value);
    }
    ring.pop();
    ring.push(9);  // wrapped: [2, 3, 4, 9]

    std::array<int, 4> full{};
    check_eq(ring.copy_to(full), std::size_t{4}, "a big enough buffer receives everything");
    check_eq(full, std::array<int, 4>{2, 3, 4, 9}, "in logical order, not address order");

    std::array<int, 2> partial{};
    check_eq(ring.copy_to(partial), std::size_t{2}, "a short buffer receives a prefix");
    check_eq(partial, std::array<int, 2>{2, 3}, "the prefix is the oldest elements");
    check_eq(ring.size(), std::size_t{4}, "copying does not consume the buffer");
}

void test_single_slot_buffer() {
    ladder::RingBuffer<int, 1> ring;
    check(ring.push(1), "a one-slot buffer accepts one element");
    check(ring.full(), "then it is full");
    check(!ring.push(2), "the second push is rejected");

    check(ring.force_push(3), "force_push replaces the only element");
    check_eq(ring[0], 3, "and the newest value is what remains");
    check_eq(ring.pop(), std::optional<int>(3), "pop returns it");
    check(ring.empty(), "leaving the buffer empty");
}

void test_clear_resets_without_deallocating() {
    Ring ring;
    for (int value = 1; value <= 4; ++value) {
        ring.push(value);
    }
    ring.force_push(5);  // dropped == 1

    ring.clear();
    check(ring.empty(), "clear empties the buffer");
    check_eq(ring.size(), std::size_t{0}, "size is zero");
    check_eq(ring.dropped(), std::size_t{1}, "the drop counter is history, not state");
    check(!ring.full(), "and it is not full");
    check(ring.push(7), "the buffer is reusable");
    check_eq(logical(ring), std::vector<int>({7}), "with the new element as the only one");
}

int run_tests() {
    test_fifo_order();
    test_full_rejects_and_changes_nothing();
    test_wraparound_keeps_the_order();
    test_force_push_drops_the_oldest();
    test_spans_expose_the_two_runs();
    test_copy_to_linearises();
    test_single_slot_buffer();
    test_clear_resets_without_deallocating();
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

    ladder::RingBuffer<int, 3> ring;
    for (int value = 1; value <= 4; ++value) {
        ring.force_push(value);  // 1 is dropped to make room for 4
    }
    std::array<int, 3> linear{};
    ring.copy_to(linear);
    std::printf(
        "size=%zu dropped=%zu order=%d,%d,%d first_run=%zu second_run=%zu\n", ring.size(),
        ring.dropped(), linear[0], linear[1], linear[2], ring.first_span().size(),
        ring.second_span().size());
    return status;
}
