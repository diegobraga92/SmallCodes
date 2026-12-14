cmake_minimum_required(VERSION 3.20)
project(tlv_codec CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

enable_testing()
add_executable(tlv_codec main.cpp)
add_test(NAME tlv_codec COMMAND tlv_codec)