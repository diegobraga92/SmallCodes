//! Deduplicating an unbounded stream in bounded memory: a Bloom filter uses a
//! fixed bit array and `k` hashes per key. It can produce false positives (a new
//! key looks seen) but never false negatives, which is exactly the trade-off a
//! streaming deduplicator wants.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// A fixed-size Bloom filter over `&str` keys.
pub struct BloomFilter {
    bits: Vec<u64>,
    bit_count: usize,
    hashes: u32,
}

impl BloomFilter {
    /// Create a filter with `bit_count` bits and `hashes` hash functions.
    pub fn new(bit_count: usize, hashes: u32) -> Self {
        assert!(bit_count > 0 && hashes > 0, "need positive size and hash count");
        let words = bit_count.div_ceil(64);
        BloomFilter {
            bits: vec![0; words],
            bit_count,
            hashes,
        }
    }

    /// The `k` bit positions for a key, using double hashing.
    fn positions(&self, key: &str) -> impl Iterator<Item = usize> + '_ {
        let h1 = hash_with_seed(key, 0);
        let h2 = hash_with_seed(key, 1) | 1; // keep it odd so it spans the space
        (0..self.hashes).map(move |i| {
            (h1.wrapping_add((i as u64).wrapping_mul(h2)) % self.bit_count as u64) as usize
        })
    }

    pub fn insert(&mut self, key: &str) {
        for pos in self.positions(key).collect::<Vec<_>>() {
            self.bits[pos / 64] |= 1u64 << (pos % 64);
        }
    }

    /// `true` if the key might have been inserted (with a small false-positive
    /// rate); never `false` for a key that was inserted.
    pub fn might_contain(&self, key: &str) -> bool {
        self.positions(key)
            .all(|pos| self.bits[pos / 64] & (1u64 << (pos % 64)) != 0)
    }
}

fn hash_with_seed(key: &str, seed: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    key.hash(&mut hasher);
    hasher.finish()
}

/// A streaming deduplicator: reports each key as new the first time it is seen.
pub struct Deduplicator {
    filter: BloomFilter,
}

impl Deduplicator {
    /// Roughly 10 bits per expected element, with 4 hashes.
    pub fn for_capacity(expected: usize) -> Self {
        Deduplicator {
            filter: BloomFilter::new(expected.max(1) * 10, 4),
        }
    }

    /// Returns `true` the first time `key` is offered, `false` afterwards (with
    /// a negligible chance of an early false positive on a truly new key).
    pub fn first_seen(&mut self, key: &str) -> bool {
        if self.filter.might_contain(key) {
            false
        } else {
            self.filter.insert(key);
            true
        }
    }
}
