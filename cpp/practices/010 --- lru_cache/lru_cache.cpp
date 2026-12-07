/// @file
/// The cache is a header-only template; this translation unit forces one instantiation so the
/// template is compiled as part of the library (and links into any user that shares the type).
#include "lru_cache.hpp"

template class ladder::LruCache<int, int>;
