# 008 — LRU cache with O(1) get/put

## Problem

Hold at most `capacity` entries, evicting the least recently *used* one (not the oldest
inserted), with `find` and `put` both O(1) on average. Every operation must also refresh
recency in O(1) — which rules out "search the list for the key", and forces the lookup
structure and the ordering structure to be kept in agreement after every mutation.

## Interface

```cpp
template <class Key, class Value, class Hash = std::hash<Key>>
class LruCache {
    explicit LruCache(std::size_t capacity);   // 0 stores nothing

    const Value* find(const Key& key);         // hit refreshes recency; nullptr on miss
    const Value* peek(const Key& key) const;   // hit does *not* refresh recency
    bool contains(const Key& key) const;

    template <class V> void put(Key key, V&& value);  // insert or overwrite, then refresh
    bool erase(const Key& key);

    std::size_t size() const noexcept;
    std::size_t capacity() const noexcept;
    bool empty() const noexcept;
    const Key* least_recent_key() const noexcept;

    long hits() const noexcept;
    long misses() const noexcept;
    long evictions() const noexcept;

    std::vector<Key> keys_in_order() const;    // most recent first
    bool invariant_holds() const;              // the oracle the tests use
};
```

## Why this design

**Two structures, one bridge.** A `std::list<Entry>` ordered most-recent-first gives O(1)
move-to-front and O(1) victim removal. A `std::unordered_map<Key, list::iterator>` gives O(1)
*location*. The bridge is storing list iterators in the map — sound only because `splice` and
`push_front` never invalidate iterators to other nodes.

**Recency is a `splice`, not an erase-then-insert.** `entries_.splice(entries_.begin(), entries_, position)`
relinks one node; the map's stored iterator still points at it, the value is never copied, and
nothing is allocated. Erase-then-push_front would invalidate the stored iterator, and reading it
afterwards is a use-after-free.

**`find` is not `const`, and `peek` exists for the read that must not disturb eviction.** An LRU
hit changes which entry will be evicted next, so a `const` `find` would have to mutate through
`mutable` — and then every const member function could change eviction order. Splitting the two
names keeps the mutation visible at the call site.

**`put` returns nothing and takes `V&&`.** The value is forwarded into the node, so a
`std::unique_ptr` payload is moved, never copied; `find` returns a pointer rather than a copy
for the same reason.

**Zero capacity is a real case, not UB.** `put` returns immediately when `capacity_ == 0`
instead of calling `evict_least_recent()` on an empty list (`std::prev(end())` would be UB).

**The index insert is guarded.** If `index_.emplace` throws after `push_front` succeeded, the
node is popped again — otherwise the list holds an entry the index cannot see, and the next
eviction erases the wrong key from the map.

**`invariant_holds()` is the oracle.** Every mutation is followed by a check that both
structures have the same size, that every index iterator points at a node, and that each node's
key equals the index key that refers to it. The random workload test calls it 4000 times.

## Complexity

| operation | time | notes |
|---|---|---|
| `find` (hit) | O(1) average | hash lookup + `splice`: no allocation, no copy |
| `find` (miss) | O(1) average | |
| `put` (existing key) | O(1) average | move-assign the value, then `splice` |
| `put` (new key) | O(1) average | one eviction + `push_front` + index insert |
| `erase` | O(1) average | both structures |
| `keys_in_order` | O(n) | the only linear operation |

Space is O(capacity): one list node plus one index entry per live key. Worst case for hash
operations is O(n) on a pathological hash or during a rehash, as for any unordered container.


## What breaks

* **The test that perturbs what it measures.** The first version of
  `test_find_refreshes_recency` probed with `find("b")` and `find("a")` *before* asserting
  `keys_in_order() == {"c", "a"}` — and failed, because the probe refreshed `"a"` and the order
  was then `{"a", "c"}`. The cache was right; the assertion was reading state its own reads had
  changed. The check now comes first, with the reason written down.
* **`erase` + `push_front` instead of `splice`.** The map's stored iterator dangles; the next
  `find` on that key dereferences freed memory (ASan: heap-use-after-free) and
  `invariant_holds()` returns false immediately.
* **Evicting the list node before erasing the index.** `index_.erase(victim->key)` would run on
  a destroyed `Key` — for `std::string` that is a read of freed bytes, and the wrong entry may
  be erased. Hence the index is erased *first*.
* **Evicting after inserting** (instead of before). With `capacity == 1` the entry just added
  is the least recent, so `put` evicts itself; the cache is permanently empty and
  `size() > capacity()` is never observed because nothing is ever stored.
* **Missing the `capacity_ == 0` guard.** `evict_least_recent()` runs `std::prev(entries_.end())`
  on an empty list: UB rather than an exception.
* **`mutable` + `const find`.** Legal, compiles, and lets a `const` cache reorder its own
  eviction victims — the hits/misses test would then disagree with the documented contract.
* **Unguarded `index_.emplace`.** A throwing hash leaves a node the index cannot reach;
  `invariant_holds()` catches it on the next operation, and eviction then erases a key the map
  does not contain.

## Drills

* [`S04`](../../README.md#s04--container-choice-lab) — replace the `unordered_map` index with a
second `std::list` and measure how many operations stop being O(1). * Add `resize(std::size_t
new_capacity)` and decide what shrinking must evict — then write the invariant checks that prove
it. * Make the threat concrete: delete the `try`/`catch` around `index_.emplace`, use a hash
that throws on the second call, and watch `invariant_holds()` fail.

## Provenance

Source: `refreshers/08_containers.cpp`. Ladder: `008`, tier T1, drills `S04`.
Contract: `main.cpp` + `--selftest` + this file (see `docs/ARTEFACT.md`).
