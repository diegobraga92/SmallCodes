cmake_minimum_required(VERSION 3.20)
project(signal_timeout CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(signal_timeout main.cpp)
add_test(NAME signal_timeout COMMAND signal_timeout)