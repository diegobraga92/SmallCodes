cmake_minimum_required(VERSION 3.20)
project(posix_file_copy CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(posix_file_copy main.cpp)
add_test(NAME posix_file_copy COMMAND posix_file_copy)