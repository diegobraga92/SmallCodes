cmake_minimum_required(VERSION 3.20)
project(streaming_median CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(streaming_median streaming_median.cpp)
target_include_directories(streaming_median PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(streaming_median_demo main.cpp)
target_link_libraries(streaming_median_demo PRIVATE streaming_median)

add_executable(streaming_median_tests tests.cpp)
target_link_libraries(streaming_median_tests PRIVATE streaming_median GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(streaming_median_tests)
