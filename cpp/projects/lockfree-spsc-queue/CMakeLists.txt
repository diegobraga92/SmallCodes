cmake_minimum_required(VERSION 3.20)
project(lockfree_spsc_queue CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
enable_testing()
add_executable(lockfree_spsc_queue main.cpp)
target_link_libraries(lockfree_spsc_queue PRIVATE Threads::Threads)
add_test(NAME lockfree_spsc_queue COMMAND lockfree_spsc_queue --selftest)
