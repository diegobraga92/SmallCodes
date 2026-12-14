/// @file
#include <cstdio>

#include "lru_cache.hpp"

int main() {
    ladder::LruCache<int, int> cache(2);
    cache.put(1, 1);
    cache.put(2, 2);
    cache.get(1);
    cache.put(3, 3);  // evicts 2
    std::printf("get(1)=%d get(2)=%d get(3)=%d\n", cache.get(1).value_or(-1),
                cache.get(2).value_or(-1), cache.get(3).value_or(-1));
    return 0;
}
