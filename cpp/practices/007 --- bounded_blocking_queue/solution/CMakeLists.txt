cmake_minimum_required(VERSION 3.20)
project(bounded_blocking_queue CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
find_package(GTest REQUIRED)
enable_testing()

add_library(bounded_blocking_queue bounded_blocking_queue.cpp)
target_include_directories(bounded_blocking_queue PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(bounded_blocking_queue PUBLIC Threads::Threads)

add_executable(bounded_blocking_queue_demo main.cpp)
target_link_libraries(bounded_blocking_queue_demo PRIVATE bounded_blocking_queue)

add_executable(bounded_blocking_queue_tests tests.cpp)
target_link_libraries(bounded_blocking_queue_tests PRIVATE bounded_blocking_queue GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(bounded_blocking_queue_tests)
