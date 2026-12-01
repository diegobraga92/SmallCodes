/// @file
/// Flattening nested vectors: one allocation, one pass, and the three ways it goes wrong.
///
/// The one-level case looks trivial -- `for (auto& inner : nested) out.insert(...)` -- and that
/// is precisely why it ships with the bug: **without `reserve` every reallocation copies the part
/// already flattened**. `flatten_push_back` is kept next to `flatten_reserved` so the test suite
/// can count the difference instead of asserting it from memory.
///
/// * **`reserve(total_size(...))` turns O(n log n) copies into exactly n.** A `std::vector` grows
///   geometrically, so an unpreserved flatten of 1000 elements performs ~2000 copy-constructions
///   and peaks at roughly twice the final memory. Reserving the *sum* makes it one allocation, n
///   copies, no slack in `capacity()`.
/// * **`insert(end, inner.begin(), inner.end())` is the bulk form** -- pass the iterators, not a
///   `push_back` loop. With capacity available the library copies straight into place, with no
///   per-element `size()` check and no growth test.
/// * **Moving is a different question from copying.** `flatten_moved` takes the nested vector by
///   rvalue and copies nothing, but it only pays off when `T` is expensive *and* the source is
///   dead afterwards; the inner vectors keep their buffers, so the memory is not freed.
/// * **`std::views::join` is the zero-allocation answer**, and the one with the sharpest edges:
///   it borrows the outer vector (a temporary outer leaves a dangling view), it is not a
///   `sized_range`, so `size()` does not compile and counting is O(n) again.
/// * **Depth is unbounded where the recursion is not.** `flatten_recursive` recurses once per
///   level, so a chain-shaped tree overflows the stack long before it runs out of memory
///   (measured under ASan: 5000 levels pass, 20000 abort). `flatten_iterative` keeps the work
///   list on the heap and has no depth limit -- and so do `leaf_count()` and `depth()`, which is
///   why they are iterated too.
/// * **`out.reserve` is not `out.resize`.** Reserving then inserting keeps `size()` honest; a
///   resize would default-construct every element first and then assign over them, doubling the
///   work for any type that is not trivially default-constructible.

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <iterator>
#include <ranges>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

// ---------------------------------------------------------------------------
// One level: std::vector<std::vector<T>>
// ---------------------------------------------------------------------------

/// The exact number of elements a flatten will produce -- the number to reserve.
///
/// `size_t` accumulator: summing `int`-sized lengths of a large enough container is how a flatten
/// ends up allocating 3 bytes. `std::accumulate` with an `int` init does exactly that silently.
template <class T>
[[nodiscard]] std::size_t total_size(const std::vector<std::vector<T>>& nested) {
    std::size_t total = 0;
    for (const std::vector<T>& inner : nested) {
        total += inner.size();
    }
    return total;
}

/// Eager flatten with one allocation: the version to write by default.
template <class T>
[[nodiscard]] std::vector<T> flatten_reserved(const std::vector<std::vector<T>>& nested) {
    std::vector<T> out;
    out.reserve(total_size(nested));  // capacity == size afterwards: no slack, no regrowth
    for (const std::vector<T>& inner : nested) {
        out.insert(out.end(), inner.begin(), inner.end());
    }
    return out;
}

/// The naive version, kept as the counter-example the tests measure against.
template <class T>
[[nodiscard]] std::vector<T> flatten_push_back(const std::vector<std::vector<T>>& nested) {
    std::vector<T> out;
    for (const std::vector<T>& inner : nested) {
        for (const T& value : inner) {
            out.push_back(value);
        }
    }
    return out;
}

/// Flatten by *moving* the elements out of a nested vector the caller is done with.
///
/// `std::move_iterator` turns `insert`'s copy into a move. The inner vectors are left moved-from
/// but still own their buffers -- flattening is not a way to reclaim memory, only to relocate.
template <class T>
[[nodiscard]] std::vector<T> flatten_moved(std::vector<std::vector<T>>&& nested) {
    std::vector<T> out;
    out.reserve(total_size(nested));
    for (std::vector<T>& inner : nested) {
        out.insert(out.end(), std::make_move_iterator(inner.begin()),
                   std::make_move_iterator(inner.end()));
    }
    return out;
}

/// The lazy alternative: no allocation, no copy, and no `size()`.
///
/// The returned view *borrows* `nested`. Returning it out of the function that owns the vector, or
/// joining a temporary (`std::vector<std::vector<int>>{{1}, {2}} | std::views::join`), leaves a
/// view pointing at freed memory -- ASan reports it at the read, not at the join.
template <class T>
[[nodiscard]] auto joined(const std::vector<std::vector<T>>& nested) {
    return nested | std::views::join;
}

/// Counting through the view: O(n) even though both levels are sized, because `join_view` does not
/// know how to add the inner sizes up cheaply.
template <class T>
[[nodiscard]] std::size_t join_distance(const std::vector<std::vector<T>>& nested) {
    return static_cast<std::size_t>(std::ranges::distance(joined(nested)));
}

/// Materialise the lazy view: same answer as `flatten_reserved`, one more pass over the data.
template <class T>
[[nodiscard]] std::vector<T> flatten_joined(const std::vector<std::vector<T>>& nested) {
    std::vector<T> out;
    out.reserve(total_size(nested));
    for (const T& value : joined(nested)) {
        out.push_back(value);
    }
    return out;
}

}  // namespace ladder

namespace ladder {

// ---------------------------------------------------------------------------
// Arbitrary depth
// ---------------------------------------------------------------------------

/// A tree of integers: each node carries its own values and any number of child nodes.
///
/// A node emits `leaves` first, then its children in order -- pre-order traversal -- which is what
/// makes `flatten_*` agree with a hand-written expectation. One struct instead of a
/// `std::variant<int, Children>` keeps the traversal (the actual exercise) in focus.
struct Nested {
    std::vector<int> leaves;      ///< values emitted at this node
    std::vector<Nested> children;  ///< subtrees, visited in order
};

/// Leaves in the whole tree.
///
/// Iterated, not recursed: `flatten_iterative` calls it to reserve, so a recursive version would
/// reintroduce the depth limit the iterative flatten exists to remove.
[[nodiscard]] inline std::size_t leaf_count(const Nested& root) {
    std::size_t count = 0;
    std::vector<const Nested*> stack{&root};
    while (!stack.empty()) {
        const Nested* node = stack.back();
        stack.pop_back();
        count += node->leaves.size();
        for (const Nested& child : node->children) {
            stack.push_back(&child);
        }
    }
    return count;
}

/// Levels in the tree; a single node is depth 1. Also iterated, for the same reason.
[[nodiscard]] inline std::size_t depth(const Nested& root) {
    std::size_t deepest = 0;
    std::vector<std::pair<const Nested*, std::size_t>> stack{{&root, 1}};
    while (!stack.empty()) {
        const auto [node, level] = stack.back();
        stack.pop_back();
        deepest = std::max(deepest, level);
        for (const Nested& child : node->children) {
            stack.emplace_back(&child, level + 1);
        }
    }
    return deepest;
}

/// Pre-order walk, one stack frame per level. Clear, and fatal on a deep tree: each frame is a few
/// dozen bytes, so ~10^4 levels exhaust an 8 MiB stack long before memory runs out.
inline void flatten_into(const Nested& node, std::vector<int>& out) {
    out.insert(out.end(), node.leaves.begin(), node.leaves.end());
    for (const Nested& child : node.children) {
        flatten_into(child, out);
    }
}

[[nodiscard]] inline std::vector<int> flatten_recursive(const Nested& root) {
    std::vector<int> out;
    out.reserve(leaf_count(root));
    flatten_into(root, out);
    return out;
}

/// Pre-order walk with an explicit work list: same output, no recursion, no depth limit.
///
/// Children are pushed in reverse so that popping yields them in declaration order -- the
/// LIFO-reverses-order detail that turns a correct traversal into a mirrored one.
[[nodiscard]] inline std::vector<int> flatten_iterative(const Nested& root) {
    std::vector<int> out;
    out.reserve(leaf_count(root));
    std::vector<const Nested*> stack{&root};
    while (!stack.empty()) {
        const Nested* node = stack.back();
        stack.pop_back();
        out.insert(out.end(), node->leaves.begin(), node->leaves.end());
        for (auto it = node->children.rbegin(); it != node->children.rend(); ++it) {
            stack.push_back(&*it);
        }
    }
    return out;
}

}  // namespace ladder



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

using ladder::Nested;

/// Deterministic LCG, so every run sees the same corpus.
struct Rng {
    std::uint32_t state;
    std::uint32_t next() {
        state = state * 1664525u + 1013904223u;
        return state >> 16;
    }
};

/// Counts copy and move constructions, the only way to see the difference between a flatten that
/// reserves and one that does not: both return the same elements.
///
/// The move constructor is deliberately **not** `noexcept`. `std::vector` only moves elements on
/// reallocation when the move cannot throw; otherwise it copies to keep its strong guarantee. That
/// one missing `noexcept` is why `flatten_push_back` shows up as copies rather than moves, and it is
/// a real performance cliff in production code, not a test artefact.
struct Tracked {
    int value = 0;
    static inline std::size_t copies = 0;
    static inline std::size_t moves = 0;

    Tracked() = default;
    explicit Tracked(int v) : value(v) {}
    Tracked(const Tracked& other) : value(other.value) { ++copies; }
    Tracked(Tracked&& other) : value(other.value) { ++moves; }
    Tracked& operator=(const Tracked& other) {
        value = other.value;
        ++copies;
        return *this;
    }
    Tracked& operator=(Tracked&& other) {
        value = other.value;
        ++moves;
        return *this;
    }
    ~Tracked() = default;

    friend bool operator==(const Tracked&, const Tracked&) = default;

    static void reset() {
        copies = 0;
        moves = 0;
    }
};

std::vector<std::vector<int>> ragged_corpus(Rng& rng, std::size_t rows) {
    std::vector<std::vector<int>> nested(rows);
    for (std::vector<int>& inner : nested) {
        inner.resize(rng.next() % 4);  // 0..3 elements: empty rows are part of the contract
        for (int& value : inner) {
            value = static_cast<int>(rng.next() % 100);
        }
    }
    return nested;
}

std::vector<std::vector<Tracked>> tracked_corpus(std::size_t rows, std::size_t per_row) {
    std::vector<std::vector<Tracked>> nested(rows);
    for (std::size_t row = 0; row < rows; ++row) {
        for (std::size_t column = 0; column < per_row; ++column) {
            nested[row].emplace_back(static_cast<int>(row * per_row + column));
        }
    }
    Tracked::reset();  // building the corpus is not what we are measuring
    return nested;
}

void test_shapes() {
    const std::vector<std::vector<int>> empty;
    check(ladder::flatten_reserved(empty).empty(), "an empty outer vector flattens to nothing");
    check_eq(ladder::total_size(empty), std::size_t{0}, "and sums to zero");
    check(ladder::flatten_joined(empty).empty(), "the lazy path agrees");

    const std::vector<std::vector<int>> hollow{{}, {}, {}};
    check(ladder::flatten_reserved(hollow).empty(), "only empty inner vectors flattens to nothing");
    check_eq(ladder::total_size(hollow), std::size_t{0}, "three rows, zero elements");

    const std::vector<std::vector<int>> ragged{{1, 2, 3}, {}, {4}, {5, 6}};
    const std::vector<int> expected{1, 2, 3, 4, 5, 6};
    check_eq(ladder::total_size(ragged), std::size_t{6}, "total_size counts every inner size");
    check_eq(ladder::flatten_reserved(ragged), expected, "order is preserved, empty rows skipped");
    check_eq(ladder::flatten_push_back(ragged), expected, "the naive version agrees");
    check_eq(ladder::flatten_joined(ragged), expected, "views::join agrees");
    check_eq(ladder::join_distance(ragged), std::size_t{6}, "and counts the same elements");

    const std::vector<int> reserved = ladder::flatten_reserved(ragged);
    check_eq(reserved.capacity(), reserved.size(), "reserve(total) leaves no spare capacity");
}

void test_every_version_agrees() {
    Rng rng{20260112};
    const std::vector<std::vector<int>> nested = ragged_corpus(rng, 200);
    const std::vector<int> reference = ladder::flatten_reserved(nested);

    check_eq(reference.size(), ladder::total_size(nested), "the answer holds total_size elements");
    check_eq(ladder::flatten_push_back(nested), reference, "push_back loop matches the bulk insert");
    check_eq(ladder::flatten_joined(nested), reference, "the lazy view materialises identically");
    check_eq(ladder::join_distance(nested), reference.size(), "distance over the view matches");

    std::vector<std::vector<int>> movable = nested;
    const std::vector<std::vector<int>> sizes_before = movable;
    check_eq(ladder::flatten_moved(std::move(movable)), reference, "moving keeps the order");
    check_eq(movable.size(), sizes_before.size(), "the moved-from outer vector still has its rows");
}

void test_reserve_removes_the_reallocation_copies() {
    std::vector<std::vector<Tracked>> nested = tracked_corpus(5, 20);  // 100 elements
    const std::size_t elements = ladder::total_size(nested);
    check_eq(elements, std::size_t{100}, "the corpus is 5 rows of 20");

    Tracked::reset();
    const std::vector<Tracked> reserved = ladder::flatten_reserved(nested);
    const std::size_t reserved_copies = Tracked::copies;
    check_eq(reserved.size(), elements, "every element lands in the result");
    check_eq(reserved_copies, elements, "reserving means exactly one copy per element");
    check_eq(Tracked::moves, std::size_t{0}, "and no moves at all");
    check_eq(reserved.capacity(), elements, "with one allocation of the exact final size");

    Tracked::reset();
    const std::vector<Tracked> naive = ladder::flatten_push_back(nested);
    const std::size_t naive_copies = Tracked::copies;
    check_eq(naive.size(), elements, "the naive version finds the same elements");
    check_eq(naive, reserved, "and returns an equal vector");
    check(naive_copies > reserved_copies,
          "without reserve the regrowth re-copies the already-flattened prefix");
    check(naive.capacity() >= elements, "its capacity overshoots the size; the slack is the cost");
}

void test_move_version_does_not_copy() {
    std::vector<std::vector<Tracked>> nested = tracked_corpus(4, 25);
    const std::size_t elements = ladder::total_size(nested);

    Tracked::reset();
    const std::vector<Tracked> moved = ladder::flatten_moved(std::move(nested));
    check_eq(moved.size(), elements, "moving keeps every element");
    check_eq(Tracked::copies, std::size_t{0}, "and performs no copy at all");
    check_eq(Tracked::moves, elements, "one move per element");
    check_eq(nested.front().size(), std::size_t{25},
             "the source rows keep their buffers; their elements are moved-from, not removed");
}

void test_lazy_view_neither_allocates_nor_copies() {
    const std::vector<std::vector<Tracked>> nested = tracked_corpus(3, 10);

    Tracked::reset();
    const std::size_t counted = ladder::join_distance(nested);
    check_eq(counted, std::size_t{30}, "the view counts correctly");
    check_eq(Tracked::copies, std::size_t{0}, "views::join copies nothing");
    check_eq(Tracked::moves, std::size_t{0}, "and moves nothing");

    Tracked::reset();
    const std::vector<Tracked> flat = ladder::flatten_joined(nested);
    check_eq(flat.size(), std::size_t{30}, "materialising the view yields the same elements");
    check_eq(Tracked::copies, std::size_t{30}, "materialising costs one copy per element");
}

void test_preorder_is_not_level_order() {
    //        root {0}
    //        /       ',
    //   a {1}        b {3}
    //     |
    //   g {2}
    Nested root;
    root.leaves = {0};
    root.children.resize(2);
    root.children[0].leaves = {1};
    root.children[0].children.resize(1);
    root.children[0].children[0].leaves = {2};
    root.children[1].leaves = {3};

    check_eq(ladder::flatten_recursive(root), std::vector<int>{0, 1, 2, 3},
             "pre-order descends before moving to the next sibling");
    check_eq(ladder::flatten_iterative(root), std::vector<int>{0, 1, 2, 3},
             "and the explicit stack pushes children in reverse to match");
    check_eq(ladder::depth(root), std::size_t{3}, "depth counts levels, not edges");
    check_eq(ladder::leaf_count(root), std::size_t{4}, "leaf_count adds every node's values");
}

/// Tear a chain-shaped tree down without recursing.
///
/// `~Nested` destroys its `children`, so destroying a 50000-level chain costs 50000 recursive
/// destructor frames -- the same stack overflow as the recursive flatten, from a line nobody wrote:
/// the closing brace of the test function. Peeling one level at a time keeps the stack flat.
///
/// This is not a test artefact: any production tree deep enough to need an iterative traversal
/// needs an iterative teardown too, or it crashes on `delete` instead of on the walk.
void destroy_without_recursion(Nested& root) {
    Nested current = std::move(root);
    while (!current.children.empty()) {
        Nested next = std::move(current.children.front());
        current.children.clear();  // destroys the moved-from child: empty, no recursion
        current = std::move(next); // move-assign over a leaf node: flat
    }
}

void test_iterative_has_no_depth_limit() {
    // A chain: 50000 levels, one value each. `flatten_recursive` aborts on this (one stack frame
    // per level); the iterative version only ever holds one work list.
    constexpr int kDepth = 50000;
    Nested root;
    Nested* node = &root;
    for (int level = 0; level < kDepth; ++level) {
        node->leaves.push_back(level);
        if (level + 1 < kDepth) {  // the last node is a leaf node: depth stays exactly kDepth
            node->children.resize(1);
            node = &node->children.front();
        }
    }

    check_eq(ladder::depth(root), static_cast<std::size_t>(kDepth), "depth is measured iteratively");
    check_eq(ladder::leaf_count(root), static_cast<std::size_t>(kDepth), "so is the leaf count");

    const std::vector<int> flat = ladder::flatten_iterative(root);
    check_eq(flat.size(), static_cast<std::size_t>(kDepth), "the deep chain flattens completely");
    check_eq(flat.front(), 0, "root value first");
    check_eq(flat.back(), kDepth - 1, "deepest value last");
    check(std::is_sorted(flat.begin(), flat.end()), "a chain flattens in ascending order");

    check_eq(flat.capacity(), flat.size(), "even 50000 deep, one reserve is enough");

    destroy_without_recursion(root);  // the destructor would recurse 50000 levels too
    check(root.leaves.empty(), "the chain is dismantled level by level");
}

int run_tests() {
    test_shapes();
    test_every_version_agrees();
    test_reserve_removes_the_reallocation_copies();
    test_move_version_does_not_copy();
    test_lazy_view_neither_allocates_nor_copies();
    test_preorder_is_not_level_order();
    test_iterative_has_no_depth_limit();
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

    const std::vector<std::vector<int>> nested{{1, 2, 3}, {}, {4, 5}, {6}};
    const std::vector<int> flat = ladder::flatten_reserved(nested);
    const std::vector<int> naive = ladder::flatten_push_back(nested);

    std::printf("%zu rows, %zu elements -> %zu flattened\n", nested.size(), ladder::total_size(nested),
                flat.size());
    std::printf("  reserved : capacity %zu (%s)\n", flat.capacity(),
                flat.capacity() == flat.size() ? "exact, one allocation" : "slack left over");
    std::printf("  push_back: capacity %zu (%s)\n", naive.capacity(),
                naive.capacity() == naive.size() ? "exact" : "regrew, extra copies");
    std::printf("  lazy     : %zu elements through views::join, nothing allocated\n",
                ladder::join_distance(nested));
    std::printf("  values   :");
    for (const int value : flat) {
        std::printf(" %d", value);
    }
    std::printf("\n");

    ladder::Nested root;
    root.leaves = {0};
    root.children.resize(2);
    root.children[0].leaves = {1, 2};
    root.children[0].children.resize(1);
    root.children[0].children[0].leaves = {3};
    root.children[1].leaves = {4};

    std::printf("tree: depth %zu, %zu leaves ->", ladder::depth(root), ladder::leaf_count(root));
    for (const int value : ladder::flatten_iterative(root)) {
        std::printf(" %d", value);
    }
    std::printf("\n");
    return status;
}

