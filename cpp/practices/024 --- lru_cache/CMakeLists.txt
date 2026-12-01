add_executable(lru_cache main.cpp)
add_test(NAME lru_cache COMMAND lru_cache --selftest)
