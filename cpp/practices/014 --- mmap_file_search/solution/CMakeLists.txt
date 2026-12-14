cmake_minimum_required(VERSION 3.20)
project(mmap_file_search CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(mmap_file_search main.cpp)
add_test(NAME mmap_file_search COMMAND mmap_file_search)