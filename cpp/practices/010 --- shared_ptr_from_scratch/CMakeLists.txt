cmake_minimum_required(VERSION 3.20)
project(shared_ptr_from_scratch CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(GTest REQUIRED)
enable_testing()

add_library(shared_ptr_from_scratch shared_ptr_from_scratch.cpp)
target_include_directories(shared_ptr_from_scratch PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(shared_ptr_from_scratch_tests tests.cpp)
target_link_libraries(shared_ptr_from_scratch_tests PRIVATE shared_ptr_from_scratch GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(shared_ptr_from_scratch_tests)
