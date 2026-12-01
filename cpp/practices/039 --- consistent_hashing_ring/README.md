# 039 · Consistent hashing ring

Keys and nodes are hashed onto one circle; a key belongs to the first node clockwise from it. Adding a node
takes only its neighbours' share (measured here: 21.7% for a fifth node, against ~80% for `hash % n`), and
removing one moves exactly its own keys.

## Problem

- `ConsistentHashRing(replicas).add_node(name)` places `replicas` virtual points, each hashed from
  `name#i`. `remove_node(name)` erases exactly those points. `node_for(key)` returns the owner: the first
  point clockwise, wrapping past the end of the ring to the beginning.
- An empty ring returns an empty `string_view` rather than inventing a default node, so an unconfigured
  client fails visibly instead of sending every key to node zero.
- Placement depends on the node's name and the hash function only, never on insertion order: the same nodes
  added in a different order produce a byte-identical layout.
- `add_node` returns `false` when the node is already present; `remove_node` returns `false` when it is not.
  Both are `[[nodiscard]]`, so a caller that ignores the answer is told about it at compile time.
- A colliding virtual point is linear-probed to the next free position instead of displacing the point that
  is already there, so no replica is silently lost.

## Interface

```cpp
[[nodiscard]] inline std::uint64_t mix64(std::uint64_t value) noexcept;      // SplitMix64 finalizer
[[nodiscard]] inline std::uint64_t ring_hash(std::string_view text) noexcept; // FNV-1a then mix64

class ConsistentHashRing {
public:
    explicit ConsistentHashRing(std::size_t replicas = 100);
    [[nodiscard]] bool add_node(const std::string& node);       // false: already present
    [[nodiscard]] bool remove_node(const std::string& node);    // false: not present
    [[nodiscard]] std::string_view node_for(std::string_view key) const;  // empty when the ring is empty
    [[nodiscard]] std::size_t size() const noexcept;            // nodes
    [[nodiscard]] std::size_t points() const noexcept;          // virtual points
    [[nodiscard]] std::size_t replicas() const noexcept;
    [[nodiscard]] std::vector<std::pair<std::uint64_t, std::string>> layout() const;
};
```

## Why this design

1. **The measured promise is "few keys move", not "consistent".** With four nodes holding 6000 keys, adding
   a fifth moves 21.7% of them — the ideal is 20%, and `hash(key) % n` would move about 80%. The test asserts
   a band (`10% < moved < 32%`) rather than an exact number, because an exact number would be a property of
   the hash function rather than of the algorithm.
2. **Removal is exact, and the test checks it key by key.** For 2000 keys, every key that used to belong to
   the removed node now belongs to somebody else, and *no other key moved*. That is a stronger and cheaper
   assertion than the addition case, and it is the one that catches a `remove_node` that rebuilds the ring.
3. **Virtual nodes exist because points are not evenly spaced.** With one point per node, three nodes can
   split 70/20/10 — a random point on a circle is uniformly distributed, but three samples are not. At 100
   replicas the same three nodes land inside 22–29% each. The test compares the *spread* at 1 and at 100
   instead of hard-coding either.
4. **FNV-1a alone would reintroduce the skew.** Its avalanche is weak on short, similar strings, and
   `node#0`, `node#1`, `node#2` are exactly that: neighbouring hashes, neighbouring points, clustered
   ownership. `mix64` — the SplitMix64 finalizer — spreads the bits, and the ring's uniformity comes from
   `mix64` plus replicas together. Neither alone is enough.
5. **A sorted map is the ring.** `std::map<uint64_t, std::string>` gives `lower_bound` in O(log p) for the
   successor rule, O(log p) insertion, and iteration in ring order for free (which is what `layout()` and the
   demo print). A sorted `vector` would be smaller and cache-friendlier but would make insertion O(p) — the
   wrong trade for a ring that changes membership.
6. **The wrap-around case is one line and a classic bug.** `lower_bound` returns `end()` for a key hashed past
   the last point; the owner is then `begin()`, because the ring is a circle. Forgetting it loses a
   contiguous slice of the hash space — roughly 1/p of the keys — and shows up as one node holding less than
   it should.
7. **Collisions are resolved rather than assumed away.** A 64-bit space makes them unlikely, not impossible,
   and `map::emplace` on an existing key silently drops the insert — which would remove a replica from the
   ring and hand its slice to the neighbour. Linear probing keeps every replica addressable, at the cost of
   a point that is one above its hash (a stated, tiny distortion).
8. **Order independence is what makes the ring a contract between processes.** Two clients that know the same
   node set must place keys identically, whatever order their configuration file listed them in. Comparing
   full `layout()` vectors is the cheapest possible proof, and it fails loudly if a future change ever mixes
   insertion order into the hash.

## Complexity

| operation | cost |
|---|---|
| `add_node` | O(replicas · log p): one hash and one map insert per virtual point |
| `remove_node` | O(p): one full scan of the ring (the points are not contiguous in the map's key order) |
| `node_for` | O(log p): a single `lower_bound` plus the wrap-around check |
| `layout` | O(p) copy; the demo and the order test use it, production does not |
| memory | one `uint64_t` + one `std::string` per virtual point, so `100 × nodes` small strings |

`remove_node` is the only linear operation, and it is linear in the points rather than in the nodes: an
alternative is a secondary index from node to its points, which is what a production ring with thousands of
nodes does. At 100 nodes and 100 replicas that is 10 000 points, and a scan is microseconds.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `hash(key) % n` instead of a ring | changing `n` remaps nearly every key: a fleet-wide cache miss | `test_adding_a_node_moves_only_its_share_of_the_keys` (moved ∈ (10%, 32%), not ~80%) |
| One point per node | ownership is 70/20/10 with three nodes, so one node melts | `test_virtual_nodes_even_out_the_distribution` (spread at 1 replica vs 100) |
| A ring hash without avalanche | adjacent names get adjacent points, and the skew survives any number of replicas | the `mix64` in `ring_hash`, plus the distribution test |
| Forgetting the wrap-around | keys past the last point lose their owner (or crash on `end()`) | `test_a_key_always_maps_to_the_same_node` and `test_adding_a_node_…` (keys hash above the last point regularly) |
| Rebuilding the ring on `remove_node` | keys unrelated to the removed node move too | `test_removing_a_node_moves_exactly_its_own_keys` (`only_its_own_moved`) |
| Insertion-order-dependent hashing | two clients with the same node set disagree about placement | `test_placement_is_independent_of_insertion_order` (full `layout()` comparison) |
| `map::emplace` on a colliding point | a replica silently disappears and its slice goes to a neighbour | `insert_point`'s linear probe, exercised by the 300-point count in `test_a_key_always_maps_…` |
| A default node for an empty ring | an unconfigured client sends every key to one place and looks healthy | `test_an_empty_ring_owns_nothing` (empty view) |

## Drills

**P05 · Property-based tests and a fuzzer.** The ring's properties are stateable in one line each and worth
fuzzing: "the owner of a key is unchanged when an unrelated node joins or leaves", "every key has an owner
when the ring is non-empty", "fewer than half the keys move when one node of three changes". Exercise: add
nodes and keys from a seeded generator, apply random add/remove sequences, and assert those three properties
after every step — the third one is where a wrap-around or prob-insertion bug shows up as a slow drift rather
than a crash.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The ring itself is the
Amazon Dynamo paper's shape, and FNV-1a plus SplitMix64 are public-domain constants; what is specific to this
item is that the two claims people repeat about consistent hashing — "few keys move" and "virtual nodes make it
even" — are both measured, with the numbers printed by the demo (21.7% moved; 22–29% share per node at 100
replicas) and asserted with bands wide enough to be honest and narrow enough to fail for `hash % n`.

Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
