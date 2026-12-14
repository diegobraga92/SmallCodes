cmake_minimum_required(VERSION 3.20)
project(memory_pool_allocator CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(memory_pool_allocator main.cpp)
add_test(NAME memory_pool_allocator COMMAND memory_pool_allocator)