cmake_minimum_required(VERSION 3.20)
project(thread_pool CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
find_package(GTest REQUIRED)
enable_testing()

add_library(thread_pool thread_pool.cpp)
target_include_directories(thread_pool PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(thread_pool PUBLIC Threads::Threads)

add_executable(thread_pool_demo main.cpp)
target_link_libraries(thread_pool_demo PRIVATE thread_pool)

add_executable(thread_pool_tests tests.cpp)
target_link_libraries(thread_pool_tests PRIVATE thread_pool GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(thread_pool_tests)
