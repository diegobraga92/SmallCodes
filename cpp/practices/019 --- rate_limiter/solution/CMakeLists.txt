cmake_minimum_required(VERSION 3.20)
project(rate_limiter CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(rate_limiter main.cpp)
add_test(NAME rate_limiter COMMAND rate_limiter)