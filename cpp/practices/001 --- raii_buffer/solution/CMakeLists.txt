cmake_minimum_required(VERSION 3.20)
project(raii_buffer CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_library(raii_buffer raii_buffer.cpp)
target_include_directories(raii_buffer PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(raii_buffer_demo main.cpp)
target_link_libraries(raii_buffer_demo PRIVATE raii_buffer)

find_package(GTest REQUIRED)
enable_testing()
add_executable(raii_buffer_tests tests.cpp)
target_link_libraries(raii_buffer_tests PRIVATE raii_buffer GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(raii_buffer_tests)