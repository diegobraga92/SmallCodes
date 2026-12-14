cmake_minimum_required(VERSION 3.20)
project(fork_exec_pipeline CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(fork_exec_pipeline main.cpp)
add_test(NAME fork_exec_pipeline COMMAND fork_exec_pipeline)