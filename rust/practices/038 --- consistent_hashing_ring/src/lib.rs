//! A consistent hashing ring with virtual nodes: keys land on a node by walking a sorted circle of hashes.
//!
//! * **Why not `key.hash % n`.** With modulo hashing, adding a node renumbers almost every key — an L4 balancer
//!   with a cache behind it then throws away its entire hit rate. Consistent hashing moves only the keys that
//!   belong to the new node (~`1/(n+1)`), and `add_node_moves_only_its_own_share` measures that fraction instead
//!   of asserting it in prose.
//! * **Virtual nodes are the whole trick.** One point per node gives a wildly uneven split: the arc lengths
//!   between adjacent points are exponential-ish. Placing `replicas` points per node (hash of `"node#i"`) evens
//!   the arcs out, and `virtual_nodes_flatten_the_distribution` compares the spread of 1 replica against 64 with
//!   the same keys.
//! * **`range(hash..).next()` with a wrap.** The first point at or after the key's hash owns it; if the key hashes
//!   past the last point it wraps to the first. Forgetting the wrap drops every key in the final arc, which on a
//!   ring with few points is a visible fraction of traffic — `keys_past_the_last_point_wrap_around` pins it.
//! * **FNV-1a, on purpose.** A 64-bit FNV-1a is four lines, allocation-free, and spreads keys well enough for a
//!   sharding decision. It is *not* collision resistant, and it does not need to be: a collision costs one extra
//!   point owned by a neighbour, and `BTreeMap` makes that deterministic. Cryptographic hashing here would cost
//!   ~20 ns per lookup to prevent an attack on a ring that lives inside your own process.
//! * **No RNG anywhere.** Point hashes derive from the node name and the replica index, so the ring is identical
//!   in every process, on every machine, forever — which is what lets two services agree on key ownership without
//!   coordinating, and what makes every test here a fixed expected value.

use std::collections::{BTreeMap, BTreeSet};

/// FNV-1a, 64-bit: cheap, allocation-free, and good enough to spread keys — **after** an avalanche step.
///
/// Kept public because its weakness is part of the lesson: see `hash64`.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// FNV-1a followed by a splitmix64 finalizer — the hash the ring actually uses.
///
/// `why`: FNV's *high* bits are dominated by the first bytes, because the final multiply pushes differences
/// upwards. Inputs sharing a prefix (`user:1` … `user:2999`) therefore collapse into a handful of high-bit bands,
/// and a ring that walks the whole 64-bit space in point order sees the keys clump into a few arcs. The unit test
/// is what found it: with raw FNV the per-node counts were *identical* for 1 and for 8 virtual nodes per node,
/// which is impossible unless the extra points all landed outside the band the keys occupied. Note that
/// `raw % 16` looks perfectly even (`raw_fnv1a_low_bits_look_fine`) — the weakness only shows up when the high
/// bits matter, which is exactly the case a hash ring creates.
pub fn hash64(bytes: &[u8]) -> u64 {
    let mut hash = fnv1a(bytes);
    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94d0_49bb_1331_11eb);
    hash ^ (hash >> 31)
}

/// Hash ring over named nodes.
#[derive(Debug, Clone)]
pub struct Ring {
    replicas: usize,
    /// Point hash → node name. A `BTreeMap` gives ordered iteration and therefore `range`, which is the
    /// successor query the ring is made of.
    points: BTreeMap<u64, String>,
    nodes: BTreeSet<String>,
    /// Points lost to a hash collision with another node's point (kept for honesty, not for correctness).
    collisions: usize,
}

impl Ring {
    /// `replicas` points per node. 64–256 is the usual range; 1 is the "why does my cache not help" case.
    pub fn new(replicas: usize) -> Self {
        Self {
            replicas,
            points: BTreeMap::new(),
            nodes: BTreeSet::new(),
            collisions: 0,
        }
    }

    /// Adds a node and its virtual points. Idempotent: adding a known node changes nothing.
    pub fn add_node(&mut self, node: &str) -> bool {
        if !self.nodes.insert(node.to_owned()) {
            return false;
        }
        for replica in 0..self.replicas {
            let point = hash64(format!("{node}#{replica}").as_bytes());
            if self.points.insert(point, node.to_owned()).is_some() {
                self.collisions += 1;
            }
        }
        true
    }

    /// Removes a node and every point it owned. Returns `false` if the node was not there.
    pub fn remove_node(&mut self, node: &str) -> bool {
        if !self.nodes.remove(node) {
            return false;
        }
        self.points.retain(|_, owner| owner != node);
        true
    }

    /// The node owning `key`: the first point at or after its hash, wrapping past the end.
    pub fn get(&self, key: &str) -> Option<&str> {
        let hash = hash64(key.as_bytes());
        // The wrap: a key whose hash is greater than every point belongs to the first point on the circle.
        let (_, owner) = self
            .points
            .range(hash..)
            .next()
            .or_else(|| self.points.iter().next())?;
        Some(owner)
    }

    /// How many keys each node owns, for the distribution checks.
    pub fn owner_counts<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a str>,
    ) -> BTreeMap<String, usize> {
        let mut counts: BTreeMap<String, usize> =
            self.nodes.iter().map(|node| (node.clone(), 0)).collect();
        for key in keys {
            if let Some(owner) = self.get(key) {
                *counts.get_mut(owner).expect("owner is a registered node") += 1;
            }
        }
        counts
    }

    pub fn replicas(&self) -> usize {
        self.replicas
    }

    /// Distinct points on the circle: `nodes × replicas`, minus collisions.
    pub fn points(&self) -> usize {
        self.points.len()
    }

    pub fn collisions(&self) -> usize {
        self.collisions
    }

    pub fn nodes(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(count: usize) -> Vec<String> {
        (0..count).map(|index| format!("user:{index}")).collect()
    }

    fn owners<'a>(ring: &'a Ring, keys: &'a [String]) -> Vec<&'a str> {
        keys.iter().map(|key| ring.get(key).unwrap_or("")).collect()
    }

    fn ring_with(nodes: &[&str], replicas: usize) -> Ring {
        let mut ring = Ring::new(replicas);
        for node in nodes {
            ring.add_node(node);
        }
        ring
    }

    #[test]
    fn an_empty_ring_owns_nothing() {
        let ring = Ring::new(16);
        assert!(ring.is_empty());
        assert_eq!(ring.get("anything"), None);
        assert_eq!(ring.points(), 0);
    }

    #[test]
    fn one_node_owns_every_key() {
        let ring = ring_with(&["cache-a"], 8);
        for key in keys(100) {
            assert_eq!(ring.get(&key), Some("cache-a"));
        }
        assert_eq!(ring.points(), 8);
    }

    #[test]
    fn a_key_belongs_to_the_first_point_at_or_after_it() {
        let ring = ring_with(&["a", "b"], 1);
        let point_a = hash64(b"a#0");
        let point_b = hash64(b"b#0");
        let (low_point, low_node, high_node) = if point_a < point_b {
            (point_a, "a", "b")
        } else {
            (point_b, "b", "a")
        };

        // Probe the arc that starts at the lower point: everything in it belongs to the higher point's node.
        let probe = (0..100_000u64)
            .map(|index| format!("probe-{index}"))
            .find(|key| {
                hash64(key.as_bytes()) > low_point && hash64(key.as_bytes()) < point_a.max(point_b)
            })
            .expect("some key hashes into the arc");
        assert_eq!(
            ring.get(&probe),
            Some(high_node),
            "the successor owns the arc"
        );

        // And a key just below the lower point belongs to the lower point's node.
        let below = (0..100_000u64)
            .map(|index| format!("below-{index}"))
            .find(|key| hash64(key.as_bytes()) < low_point)
            .expect("some key hashes below the lower point");
        assert_eq!(ring.get(&below), Some(low_node));
    }

    #[test]
    fn keys_past_the_last_point_wrap_around() {
        let ring = ring_with(&["a", "b", "c"], 4);
        let last = *ring.points.keys().next_back().expect("points exist");

        // Find a key that hashes above every point on the circle: the bug scenario.
        let unwrapped = (0..100_000)
            .map(|index| format!("wrap-probe-{index}"))
            .find(|key| hash64(key.as_bytes()) > last)
            .expect("some key hashes above the largest point");
        let first_owner = ring.points.values().next().expect("a first point");
        assert_eq!(
            ring.get(&unwrapped),
            Some(first_owner.as_str()),
            "the circle wraps"
        );
    }

    #[test]
    fn adding_a_node_moves_only_its_own_share() {
        let all_keys = keys(3_000);
        let four = ring_with(&["a", "b", "c", "d"], 64);
        let before = owners(&four, &all_keys);

        let mut five = four.clone();
        five.add_node("e");
        let after = owners(&five, &all_keys);

        let moved = before
            .iter()
            .zip(&after)
            .filter(|(old, new)| old != new)
            .count();
        let share = moved as f64 / all_keys.len() as f64;
        assert!(
            (0.12..0.32).contains(&share),
            "adding the 5th node moved {share:.3} of the keys (expected ~0.2)"
        );
        // And every key that moved moved to the new node: nothing shuffled between the old ones.
        for (old, new) in before.iter().zip(&after) {
            assert!(old == new || *new == "e", "a key moved from {old} to {new}");
        }
    }

    #[test]
    fn removing_a_node_hands_its_keys_to_the_others() {
        let all_keys = keys(2_000);
        let mut ring = ring_with(&["a", "b", "c", "d"], 64);
        let before: Vec<String> = owners(&ring, &all_keys)
            .into_iter()
            .map(str::to_owned)
            .collect();

        assert!(ring.remove_node("b"));
        assert!(!ring.remove_node("b"), "the second removal finds nothing");
        let after: Vec<String> = owners(&ring, &all_keys)
            .into_iter()
            .map(str::to_owned)
            .collect();

        for (old, new) in before.iter().zip(&after) {
            if old == "b" {
                assert_ne!(new, "b", "b's keys were reassigned");
            } else {
                assert_eq!(old, new, "no key moved between surviving nodes");
            }
        }
    }

    #[test]
    fn virtual_nodes_flatten_the_distribution() {
        let all_keys = keys(3_000);
        let spread = |replicas: usize| {
            let ring = ring_with(&["a", "b", "c", "d"], replicas);
            let counts = ring.owner_counts(all_keys.iter().map(String::as_str));
            let max = *counts.values().max().expect("four nodes");
            let min = *counts.values().min().expect("four nodes");
            assert_eq!(
                counts.values().sum::<usize>(),
                all_keys.len(),
                "every key is owned"
            );
            (max - min) as f64 / (all_keys.len() as f64 / 4.0)
        };

        let single = spread(1);
        let many = spread(64);
        assert!(
            single > 0.5,
            "one point per node is badly unbalanced: spread {single:.2}"
        );
        assert!(
            many < 0.5 && many < single / 2.0,
            "64 virtual nodes should even it out: spread {many:.2} vs {single:.2} for one"
        );
    }

    #[test]
    fn every_key_is_owned_by_a_registered_node() {
        let ring = ring_with(&["a", "b", "c"], 16);
        for key in keys(500) {
            let owner = ring.get(&key).expect("three nodes");
            assert!(
                ring.nodes().any(|node| node == owner),
                "{owner} is not a node"
            );
        }
    }

    #[test]
    fn adding_a_node_twice_does_not_add_points() {
        let mut ring = Ring::new(4);
        assert!(ring.add_node("a"));
        assert!(!ring.add_node("a"));
        assert_eq!(ring.points(), 4);
        assert_eq!(ring.nodes().count(), 1);
    }

    #[test]
    fn the_layout_is_identical_in_every_process() {
        // No randomness anywhere: the same nodes and replicas give the same mapping, which is what lets two
        // services agree on ownership without talking to each other.
        let first = ring_with(&["a", "b"], 8);
        let second = ring_with(&["a", "b"], 8);
        for key in keys(200) {
            assert_eq!(first.get(&key), second.get(&key));
        }
        assert_eq!(first.points(), second.points());
    }

    #[test]
    fn fnv1a_is_stable() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325, "the FNV offset basis");
        assert_eq!(
            fnv1a(b"foobar"),
            0x85944171f73967e8,
            "the published FNV-1a test vector"
        );
        assert_eq!(fnv1a(b"foobar"), fnv1a(b"foobar"), "deterministic");
    }

    #[test]
    fn raw_fnv1a_low_bits_look_fine() {
        // `% 16` on the low bits is what a hash map does, and raw FNV passes: every bucket within 25% of the mean.
        let keys = keys(1_600);
        let mut buckets = [0usize; 16];
        for key in &keys {
            buckets[(fnv1a(key.as_bytes()) % 16) as usize] += 1;
        }
        let mean = keys.len() / 16;
        assert!(
            buckets
                .iter()
                .all(|count| *count > mean * 3 / 4 && *count < mean * 5 / 4),
            "buckets: {buckets:?}"
        );
    }

    #[test]
    fn raw_fnv1a_high_bits_collapse_for_shared_prefixes() {
        // The ring partitions the *whole* 64-bit word, so the high bits matter. With a shared prefix they collapse:
        // eight top-bit bands over 1 600 keys leave one empty and one at roughly twice the mean.
        let keys = keys(1_600);
        let mut bands = [0usize; 8];
        for key in &keys {
            bands[((fnv1a(key.as_bytes()) >> 60) & 7) as usize] += 1;
        }
        let mean = keys.len() / 8;
        assert!(
            bands.contains(&0),
            "a band should be empty with raw FNV: {bands:?}"
        );
        assert!(
            bands.iter().any(|band| *band > mean * 3 / 2),
            "a band should be overfull with raw FNV: {bands:?}"
        );
    }

    #[test]
    fn hash64_spreads_every_part_of_the_word() {
        // The mix fixes it: both the low and the high bits are even, which is what the ring needs.
        let keys = keys(1_600);
        let mut low = [0usize; 16];
        let mut high = [0usize; 8];
        for key in &keys {
            let hash = hash64(key.as_bytes());
            low[(hash % 16) as usize] += 1;
            high[((hash >> 60) & 7) as usize] += 1;
        }
        assert!(low.iter().all(|count| *count > 60), "low: {low:?}");
        assert!(high.iter().all(|count| *count > 150), "high: {high:?}");
    }
}
