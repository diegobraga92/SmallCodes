/// @file
#include <gtest/gtest.h>

#include "lru_cache.hpp"

namespace {

using Cache = ladder::LruCache<int, int>;

TEST(LruCache, PutThenGet) {
    Cache cache(2);
    cache.put(1, 100);
    cache.put(2, 200);
    EXPECT_EQ(cache.get(1), 100);
    EXPECT_EQ(cache.get(2), 200);
    EXPECT_EQ(cache.get(3), std::nullopt);
    EXPECT_EQ(cache.size(), 2u);
}

TEST(LruCache, EvictsLeastRecentlyUsed) {
    Cache cache(2);
    cache.put(1, 1);
    cache.put(2, 2);
    cache.get(1);          // 1 is now most-recently used; 2 becomes LRU
    cache.put(3, 3);       // evicts 2
    EXPECT_EQ(cache.get(2), std::nullopt);
    EXPECT_EQ(cache.get(1), 1);
    EXPECT_EQ(cache.get(3), 3);
}

TEST(LruCache, OverwriteCountsAsUse) {
    Cache cache(2);
    cache.put(1, 1);
    cache.put(2, 2);
    cache.put(1, 10);      // overwrite refreshes 1 -> 2 is LRU
    cache.put(3, 3);       // evicts 2
    EXPECT_EQ(cache.get(2), std::nullopt);
    EXPECT_EQ(cache.get(1), 10);
    EXPECT_EQ(cache.get(3), 3);
}

TEST(LruCache, ZeroCapacityStoresNothing) {
    Cache cache(0);
    cache.put(1, 1);
    EXPECT_EQ(cache.get(1), std::nullopt);
    EXPECT_EQ(cache.size(), 0u);
}

}  // namespace
