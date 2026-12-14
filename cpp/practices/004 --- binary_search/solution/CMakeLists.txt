cmake_minimum_required(VERSION 3.20)
project(binary_search CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(binary_search binary_search.cpp)
target_include_directories(binary_search PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(binary_search_demo main.cpp)
target_link_libraries(binary_search_demo PRIVATE binary_search)

add_executable(binary_search_tests tests.cpp)
target_link_libraries(binary_search_tests PRIVATE binary_search GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(binary_search_tests)
