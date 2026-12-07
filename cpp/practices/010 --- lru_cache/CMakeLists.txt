add_library(lru_cache lru_cache.cpp)
target_include_directories(lru_cache PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(lru_cache_demo main.cpp)
target_link_libraries(lru_cache_demo PRIVATE lru_cache)

ladder_add_gtest_test(lru_cache_tests tests.cpp)
target_link_libraries(lru_cache_tests PRIVATE lru_cache)
