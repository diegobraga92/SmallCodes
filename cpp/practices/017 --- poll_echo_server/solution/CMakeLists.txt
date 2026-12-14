cmake_minimum_required(VERSION 3.20)
project(poll_echo_server CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
enable_testing()
add_executable(poll_echo_server main.cpp)
target_link_libraries(poll_echo_server PRIVATE Threads::Threads)
add_test(NAME poll_echo_server COMMAND poll_echo_server)