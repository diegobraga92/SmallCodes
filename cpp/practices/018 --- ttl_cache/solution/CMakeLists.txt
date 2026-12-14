cmake_minimum_required(VERSION 3.20)
project(ttl_cache CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(ttl_cache main.cpp)
add_test(NAME ttl_cache COMMAND ttl_cache)