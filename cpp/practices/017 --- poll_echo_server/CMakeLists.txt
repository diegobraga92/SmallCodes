cmake_minimum_required(VERSION 3.20)
project(poll_echo_server CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

add_executable(poll_echo_server main.cpp)
