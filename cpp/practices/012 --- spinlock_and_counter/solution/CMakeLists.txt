cmake_minimum_required(VERSION 3.20)
project(spinlock_and_counter CXX)

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

find_package(Threads REQUIRED)
enable_testing()
add_executable(spinlock_and_counter main.cpp)
target_link_libraries(spinlock_and_counter PRIVATE Threads::Threads)
add_test(NAME spinlock_and_counter COMMAND spinlock_and_counter)