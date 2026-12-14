cmake_minimum_required(VERSION 3.20)
project(lru_cache CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(lru_cache lru_cache.cpp)
target_include_directories(lru_cache PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(lru_cache_demo main.cpp)
target_link_libraries(lru_cache_demo PRIVATE lru_cache)

add_executable(lru_cache_tests tests.cpp)
target_link_libraries(lru_cache_tests PRIVATE lru_cache GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(lru_cache_tests)
