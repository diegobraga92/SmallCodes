cmake_minimum_required(VERSION 3.20)
project(ring_buffer CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(ring_buffer ring_buffer.cpp)
target_include_directories(ring_buffer PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(ring_buffer_demo main.cpp)
target_link_libraries(ring_buffer_demo PRIVATE ring_buffer)

add_executable(ring_buffer_tests tests.cpp)
target_link_libraries(ring_buffer_tests PRIVATE ring_buffer GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(ring_buffer_tests)
