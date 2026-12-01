# 038 · Consistent hashing ring with vnodes

A sorted circle of hash points: a key walks clockwise to the first point that owns it. Adding a node moves ~`1/(n+1)`
of the keys (measured: **20.2%** when a fifth node joins four), and virtual nodes are what keep the split even.

## Problem

- `Ring::new(replicas)`; `add_node` / `remove_node` (idempotent, both report whether anything changed).
- `get(key)` → the owning node, or `None` on an empty ring.
- `owner_counts(keys)` → per-node key counts, for the distribution checks.
- A key past the last point wraps to the first: the circle has no end.
- Deterministic across processes: identical layouts on every machine, with **no RNG** anywhere.

## Interface

```rust
pub fn fnv1a(bytes: &[u8]) -> u64;   // raw FNV-1a, kept public to show its weakness
pub fn hash64(bytes: &[u8]) -> u64;  // FNV-1a + splitmix64 finalizer: what the ring uses

impl Ring {
    pub fn new(replicas: usize) -> Self;
    pub fn add_node(&mut self, node: &str) -> bool;
    pub fn remove_node(&mut self, node: &str) -> bool;
    pub fn get(&self, key: &str) -> Option<&str>;
    pub fn owner_counts<'a>(&self, keys: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, usize>;
    pub fn nodes(&self) -> impl Iterator<Item = &str>;
    pub fn points(&self) -> usize;
    pub fn collisions(&self) -> usize;
}
```

## Why this design

1. **Why not `hash % n`.** Modulo hashing renumbers almost every key when `n` changes, which for a cache behind the
   ring means throwing the hit rate away on every scale event. Consistent hashing only moves the keys that belong
   to the new node — and `adding_a_node_moves_only_its_own_share` measures both halves of that claim: ~20% moved,
   every one of them to the *new* node, nothing shuffled between the survivors.
2. **Virtual nodes are the whole trick.** One point per node gives arcs whose lengths are exponential-ish: the demo
   prints `13..379` keys across four nodes. With 64 points per node it is `179..325`, and
   `virtual_nodes_flatten_the_distribution` asserts the spread is at most half of the single-point spread. Points
   are `hash64("node#replica")`, so more replicas means a finer partition of the same circle.
3. **The wrap-around is not optional.** `range(hash..).next()` finds the successor, and a key hashing past the last
   point must fall back to the first point on the circle. Drop the fallback and every key in the final arc vanishes
   — `keys_past_the_last_point_wrap_around` hunts for such a key and pins it.
4. **A `BTreeMap` for the circle.** The ring's only query is "first point ≥ hash", which is a range scan; an ordered
   map gives that in O(log p) with no sorting step, and `p` points are also iterated in order by the tests.
5. **FNV-1a *plus* an avalanche step — and the tests prove why.** Raw FNV's high bits are dominated by the input's
   first bytes, so keys sharing a prefix (`user:1` … `user:2999`) collapse into a few high-bit bands. The ring walks
   the whole 64-bit space, so that collapse shows up as clumping; `raw_fnv1a_low_bits_look_fine` (a `% 16` split is
   even) together with `raw_fnv1a_high_bits_collapse_for_shared_prefixes` (one band empty, one at twice the mean)
   is the diagnosis, and `hash64`'s three xor-shift-multiply rounds are the fix. **The distribution test found this**:
   with raw FNV the per-node counts were identical for 1 and for 8 replicas, which is only possible if every extra
   point landed outside the band the keys occupied.
6. **`fnv1a` stays public.** Hiding the weak function would have made the ring look correct for the wrong reason.
   Two functions, three tests, and the reason for the mix is measured rather than asserted.
7. **No `rand`.** Point positions derive from the node name and replica index, so two services agree on ownership
   without coordinating. A ring seeded from `thread_rng` would give each process a different layout — a data-loss
   bug in a sharded store, not a test detail.

## Complexity

| operation | time | space |
|---|---|---|
| `add_node` | O(replicas × log p) | O(replicas) points |
| `remove_node` | O(p) — filters the point map | — |
| `get` | O(log p) — one range query plus one hash | O(1) |
| `owner_counts` | O(k log p) for k keys | O(n) |
| total | — | O(n × replicas) points |

`p = n × replicas`. The memory is the price of even distribution: 1 000 nodes at 256 replicas is 256 000 points
(tens of MB in a `BTreeMap`), which is why production rings are built once at startup and swapped atomically rather
than mutated per request.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `hash % n` instead of a ring | every key moves when a node joins: cache stampede | `adding_a_node_moves_only_its_own_share` |
| One point per node | arcs of `13..379` keys: one hot node, one idle | `virtual_nodes_flatten_the_distribution` |
| Missing wrap-around | the final arc is unowned: `None` at the boundary | `keys_past_the_last_point_wrap_around` |
| Raw FNV over the whole word | keys clump into a few arcs and replicas stop helping | `raw_fnv1a_high_bits_collapse_for_shared_prefixes` |
| A random ring per process | two services disagree on ownership: reads miss, writes split | `the_layout_is_identical_in_every_process` |
| `add_node` on a known node resetting its points | a no-op call reshuffles live keys | `adding_a_node_twice_does_not_add_points` |
| `remove_node` leaving points behind | a dead node still owns keys: silent 100% miss for them | `removing_a_node_hands_its_keys_to_the_others` |
| Hash collisions overwriting silently | a point owned by the wrong node | `collisions()` counter (0 for every test here) |

## Follow-ups

- **Bounded-load consistent hashing**: cap each node's arc so a hot key set cannot overload one node, at the cost of
  a few extra hops. That is the fix for "one key is 30% of the traffic".
- **Replication**: walk the ring `r` times to get `r` distinct owners per key, which is how Dynamo and Cassandra
  place replicas — and where rack-aware placement starts.
- **Incremental ring updates**: a `Ring` behind an `ArcSwap` so readers never block while a node drains, plus the
  hand-off protocol for the keys that moved (double-read during the transition).

## Drills

[`S08`](../../README.md#s08--arcmutex-vs-arcatomic-vs-rwlock-measured)
(shared-state placement measured, not assumed) in [§5](../../README.md#5-theory-drills).
The exercise local to this item is the bug it contains: revert `get` and `add_node` to
raw `fnv1a`, run the suite, and explain why `virtual_nodes_flatten_the_distribution`
sees *identical* counts for 1 and for 8 replicas — then confirm the diagnosis with
the top-bit band histogram in `raw_fnv1a_high_bits_collapse_for_shared_prefixes`.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row, and the C++ counterpart of this
number is unrelated. Written for this item: the finalizer and the two tests that justify it, the wrap-around probe,
the share-moved and no-collateral-movement assertions, the spread comparison, and the `collisions` counter.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
