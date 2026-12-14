cmake_minimum_required(VERSION 3.20)
project(task_engine CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
find_package(GTest REQUIRED)
enable_testing()

add_library(task_engine task_engine.cpp)
target_include_directories(task_engine PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(task_engine_demo main.cpp)
target_link_libraries(task_engine_demo PRIVATE task_engine Threads::Threads)

add_executable(task_engine_tests tests.cpp)
target_link_libraries(task_engine_tests PRIVATE task_engine Threads::Threads GTest::gtest_main)
include(GoogleTest)
gtest_discover_tests(task_engine_tests)
