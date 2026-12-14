cmake_minimum_required(VERSION 3.20)
project(top_k_frequent CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(top_k_frequent top_k_frequent.cpp)
target_include_directories(top_k_frequent PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(top_k_frequent_demo main.cpp)
target_link_libraries(top_k_frequent_demo PRIVATE top_k_frequent)

add_executable(top_k_frequent_tests tests.cpp)
target_link_libraries(top_k_frequent_tests PRIVATE top_k_frequent GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(top_k_frequent_tests)
