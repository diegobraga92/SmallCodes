cmake_minimum_required(VERSION 3.20)
project(coroutine_mini_task CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(coroutine_mini_task main.cpp)
add_test(NAME coroutine_mini_task COMMAND coroutine_mini_task --selftest)
