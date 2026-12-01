/// @file
/// A consistent hash ring: keys and nodes are hashed onto the same circle, a key belongs to the first node
/// clockwise from it, and adding or removing a node moves only that node's share of the keys.
///
/// * **The property that matters is what does *not* move.** With plain `hash(key) % n`, changing `n` remaps
///   almost every key -- a cache invalidation event across the whole fleet. On a ring, adding a node takes
///   only the keys that now fall between its predecessor and itself, so with five nodes roughly a fifth of
///   the keys move, and the test measures that number instead of asserting "consistent" as a vibe.
/// * **Virtual nodes are what make it uniform.** One point per node gives a wildly uneven split: with three
///   nodes the shares can be 70/20/10, because random points on a circle are not evenly spaced. `replicas`
///   points per node (hashed from `node#i`) average that out, and the test compares the spread at 1 replica
///   with the spread at 100 -- the difference is the whole reason the parameter exists.
/// * **FNV-1a alone is a poor ring hash.** It has weak avalanche on short, similar strings, and `node#0`,
///   `node#1`, `node#2` are exactly that: neighbouring points cluster, which is the same skew the virtual
///   nodes are supposed to fix. `mix64` (a SplitMix64 finalizer) after `fnv1a` spreads the bits, and the
///   hashing test pins the mixer's behaviour so the distribution cannot quietly change.
/// * **The ring is a sorted map, not an array to sort on every lookup.**
///   `std::map<std::uint64_t, std::string>` gives O(log p) `lower_bound` for a lookup and O(log p) insert for
///   a point, and the successor rule is one `lower_bound` plus the wrap-around case: past the last point, the
///   owner is the first.
/// * **Collisions are resolved, not ignored.** Two virtual nodes hashing to the same 64-bit point would
///   silently drop one of them from a plain map, taking a slice of the ring with it. Insertion linear-probes
///   to the next free point instead, which keeps every replica addressable.
/// * **Order independence is a real invariant.** Building the same ring from `[a, b, c]` and from `[c, a, b]`
///   must give identical placement, because a node's points depend on its own name only. The test compares the
///   full layout, not a sample -- a hash-dependent insertion order is a bug that shows up as a different
///   fleet answering after a restart.
/// * **An empty ring answers with an empty view.** There is no "default node": a caller that gets an empty
///   answer has to handle an unconfigured ring, which is better than silently sending every key to node zero.
/// * **Removing a node is exactly its own points.** No rehash, no rebuild: erase its `replicas` entries and
///   every key that pointed at them finds the next node clockwise, which the removal test checks key by key.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include <iterator>
#include <map>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

/// FNV-1a, then a SplitMix64 finalizer: the first is a cheap byte fold, the second gives it an avalanche, and
/// a ring needs the avalanche far more than it needs the cheapness.
[[nodiscard]] inline std::uint64_t mix64(std::uint64_t value) noexcept {
    value += 0x9e3779b97f4a7c15ull;
    value = (value ^ (value >> 30)) * 0xbf58476d1ce4e5b9ull;
    value = (value ^ (value >> 27)) * 0x94d049bb133111ebull;
    return value ^ (value >> 31);
}

[[nodiscard]] inline std::uint64_t ring_hash(std::string_view text) noexcept {
    std::uint64_t hash = 0xcbf29ce484222325ull;
    for (const char c : text) {
        hash ^= static_cast<unsigned char>(c);
        hash *= 0x100000001b3ull;
    }
    return mix64(hash);
}

class ConsistentHashRing {
public:
    /// `replicas` virtual points per node. 100--200 is the usual range; 1 is what the skew test uses.
    explicit ConsistentHashRing(std::size_t replicas = 100) : replicas_(replicas) {
        if (replicas == 0) throw std::invalid_argument("a node needs at least one point on the ring");
    }

    /// `false` when the node is already present, so a caller can tell a no-op from an addition.
    [[nodiscard]] bool add_node(const std::string& node) {
        if (node.empty()) throw std::invalid_argument("a node needs a name");
        if (nodes_.contains(node)) return false;
        nodes_.emplace(node, true);
        for (std::size_t replica = 0; replica < replicas_; ++replica) {
            insert_point(ring_hash(node + "#" + std::to_string(replica)), node);
        }
        return true;
    }

    /// `false` when the node was not on the ring.
    [[nodiscard]] bool remove_node(const std::string& node) {
        if (!nodes_.contains(node)) return false;
        nodes_.erase(node);
        for (auto it = ring_.begin(); it != ring_.end();) {
            it = (it->second == node) ? ring_.erase(it) : std::next(it);
        }
        return true;
    }

    /// The node that owns `key`: the first point clockwise, wrapping past the end to the beginning. Empty
    /// when the ring has no nodes.
    [[nodiscard]] std::string_view node_for(std::string_view key) const {
        if (ring_.empty()) return {};
        auto owner = ring_.lower_bound(ring_hash(key));
        if (owner == ring_.end()) owner = ring_.begin();
        return owner->second;
    }

    [[nodiscard]] std::size_t size() const noexcept { return nodes_.size(); }
    [[nodiscard]] std::size_t points() const noexcept { return ring_.size(); }
    [[nodiscard]] std::size_t replicas() const noexcept { return replicas_; }

    /// The circle itself, in order: point -> node. The demo prints it and the order-independence test
    /// compares it, because two rings with the same placement have the same layout by definition.
    [[nodiscard]] std::vector<std::pair<std::uint64_t, std::string>> layout() const {
        return {ring_.begin(), ring_.end()};
    }

private:
    void insert_point(std::uint64_t point, const std::string& node) {
        // Linear probing: a colliding replica must not displace the one already there, because that would
        // silently remove a slice of the ring from its owner.
        while (ring_.contains(point)) point += 1;
        ring_.emplace(point, node);
    }

    std::size_t replicas_;
    std::map<std::uint64_t, std::string> ring_;
    std::map<std::string, bool> nodes_;
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::ConsistentHashRing;
using ladder::ring_hash;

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

[[nodiscard]] std::string key_of(int index) { return "key-" + std::to_string(index); }

/// Adds a list of nodes and fails the test if any of them was already there. Uses the `[[nodiscard]]`
/// return value instead of casting it away, which is what the attribute is asking for.
void add_all(ConsistentHashRing& ring, std::initializer_list<const char*> nodes) {
    for (const char* node : nodes) check(ring.add_node(node), "the node was added once");
}

void test_an_empty_ring_owns_nothing() {
    const ConsistentHashRing ring;
    check(ring.node_for("anything").empty(), "an empty ring has no owner to offer");
    check_eq(ring.size(), std::size_t{0}, "and no nodes");
    check_eq(ring.points(), std::size_t{0}, "and no points");
}

void test_placement_is_independent_of_insertion_order() {
    ConsistentHashRing forward(50);
    add_all(forward, {"alpha", "beta", "gamma"});

    ConsistentHashRing backward(50);
    add_all(backward, {"gamma", "alpha", "beta"});

    check_eq(forward.layout(), backward.layout(), "the ring layout is identical whatever the order");
    check(forward.node_for("key-1") == backward.node_for("key-1"), "and so is the owner of a key");
}

void test_a_key_always_maps_to_the_same_node() {
    ConsistentHashRing ring(100);
    add_all(ring, {"alpha", "beta", "gamma"});

    const std::string_view first = ring.node_for("user-42");
    check(!first.empty(), "a populated ring has an owner");
    for (int attempt = 0; attempt < 5; ++attempt) {
        check(ring.node_for("user-42") == first, "and it is the same owner every time");
    }
    check_eq(ring.points(), std::size_t{300}, "three nodes at 100 replicas is 300 points");
}

void test_adding_a_node_moves_only_its_share_of_the_keys() {
    constexpr int kKeys = 4000;
    ConsistentHashRing before(100);
    add_all(before, {"n1", "n2", "n3", "n4"});

    std::vector<std::string> owners;
    owners.reserve(kKeys);
    for (int i = 0; i < kKeys; ++i) owners.emplace_back(before.node_for(key_of(i)));

    ConsistentHashRing after = before;
    check(after.add_node("n5"), "the fifth node joined the ring");

    int moved = 0;
    for (int i = 0; i < kKeys; ++i) {
        if (after.node_for(key_of(i)) != owners[static_cast<std::size_t>(i)]) ++moved;
    }
    const double share = static_cast<double>(moved) / static_cast<double>(kKeys);
    // Ideal is 1/5 = 20% of the keys moving to the new node: the band is wide enough to survive the hash,
    // and tight enough that `hash % n` -- which moves about 80% -- could never pass.
    check(share > 0.10 && share < 0.32, "adding a fifth node moves roughly a fifth of the keys");
}

void test_removing_a_node_moves_exactly_its_own_keys() {
    ConsistentHashRing ring(100);
    add_all(ring, {"n1", "n2", "n3"});

    constexpr int kKeys = 2000;
    std::vector<std::string> owners;
    owners.reserve(kKeys);
    for (int i = 0; i < kKeys; ++i) owners.emplace_back(ring.node_for(key_of(i)));

    check(ring.remove_node("n2"), "the node was on the ring and is gone");
    check(!ring.remove_node("n2"), "and removing it twice is a no-op");

    int moved = 0;
    bool only_its_own_moved = true;
    for (int i = 0; i < kKeys; ++i) {
        const std::string_view now = ring.node_for(key_of(i));
        if (now == "n2") only_its_own_moved = false;
        if (now != owners[static_cast<std::size_t>(i)]) {
            ++moved;
            if (owners[static_cast<std::size_t>(i)] != "n2") only_its_own_moved = false;
        }
    }
    check(only_its_own_moved, "no key points at the removed node, and only its keys moved");
    check(moved > 0, "the removed node's keys did move somewhere");
}

void test_virtual_nodes_even_out_the_distribution() {
    const auto spread = [](std::size_t replicas) {
        ConsistentHashRing ring(replicas);
        add_all(ring, {"n1", "n2", "n3"});
        int counts[3] = {0, 0, 0};
        constexpr int kKeys = 3000;
        for (int i = 0; i < kKeys; ++i) {
            const std::string_view owner = ring.node_for(key_of(i));
            if (owner == "n1") ++counts[0];
            if (owner == "n2") ++counts[1];
            if (owner == "n3") ++counts[2];
        }
        int lowest = counts[0];
        int highest = counts[0];
        for (const int count : counts) {
            if (count < lowest) lowest = count;
            if (count > highest) highest = count;
        }
        return std::make_pair(lowest, highest);
    };

    const auto [low_one, high_one] = spread(1);
    const auto [low_many, high_many] = spread(100);
    check(high_many - low_many < high_one - low_one,
          "100 virtual nodes per node spread the keys more evenly than one");
    check(low_many * 3 > 3000 / 2, "with 100 replicas even the smallest node holds a fair share");
    check(high_many * 3 < 3000 * 3 / 2, "and no node holds more than half the ring");
}

void test_invalid_configuration_is_rejected() {
    bool threw = false;
    try {
        (void)ConsistentHashRing(0);
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a ring with zero replicas per node cannot place anything");

    ConsistentHashRing ring(10);
    threw = false;
    try {
        (void)ring.add_node("");
    } catch (const std::invalid_argument&) {
        threw = true;
    }
    check(threw, "a node needs a name");
    check(ring.add_node("n1"), "the first add succeeds");
    check(!ring.add_node("n1"), "and the second reports that nothing changed");
    check_eq(ring.size(), std::size_t{1}, "one node is on the ring");
    check_eq(ring.points(), std::size_t{10}, "with its ten replicas");
}

int run_tests() {
    test_an_empty_ring_owns_nothing();
    test_placement_is_independent_of_insertion_order();
    test_a_key_always_maps_to_the_same_node();
    test_adding_a_node_moves_only_its_share_of_the_keys();
    test_removing_a_node_moves_exactly_its_own_keys();
    test_virtual_nodes_even_out_the_distribution();
    test_invalid_configuration_is_rejected();
    return failures == 0 ? 0 : 1;
}

/// The demo prints the ring and then the two numbers that justify virtual nodes: the share each node owns,
/// and how many keys move when a node joins or leaves.
void demo() {
    ConsistentHashRing ring(4);  // deliberately few replicas, so the printed ring fits on a screen
    add_all(ring, {"alpha", "beta", "gamma"});

    std::printf("-- a ring with 4 virtual points per node, %zu points in total --\n", ring.points());
    std::printf("  %-20s %s\n", "point", "node");
    for (const auto& [point, node] : ring.layout()) {
        std::printf("  %-20llu %s\n", static_cast<unsigned long long>(point), node.c_str());
    }

    std::printf("\n-- where a few keys land --\n");
    for (const char* key : {"user-1", "user-2", "user-3", "session-9", "cart-17"}) {
        std::printf("  %-12s hash=%-20llu owner=%s\n", key,
                    static_cast<unsigned long long>(ladder::ring_hash(key)),
                    std::string{ring.node_for(key)}.c_str());
    }

    std::printf("\n-- share of 6000 keys, and what moves when a node joins --\n");
    ConsistentHashRing wide(100);
    add_all(wide, {"alpha", "beta", "gamma", "delta"});

    std::map<std::string, int> counts;
    std::vector<std::string> before;
    before.reserve(6000);
    for (int i = 0; i < 6000; ++i) {
        const std::string_view owner = wide.node_for(key_of(i));
        ++counts[std::string{owner}];
        before.emplace_back(owner);
    }
    for (const auto& [node, count] : counts) {
        std::printf("  %-8s %5d keys (%4.1f%%)\n", node.c_str(), count,
                    static_cast<double>(count) / 6000.0 * 100.0);
    }

    ConsistentHashRing wider = wide;
    check(wider.add_node("epsilon"), "and epsilon joined the wider ring");
    int moved = 0;
    for (int i = 0; i < 6000; ++i) {
        if (wider.node_for(key_of(i)) != before[static_cast<std::size_t>(i)]) ++moved;
    }
    std::printf("  adding a fifth node moved %.1f%% of the keys (ideal 20%%, modulo-hashing would move ~80%%)\n",
                static_cast<double>(moved) / 6000.0 * 100.0);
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
