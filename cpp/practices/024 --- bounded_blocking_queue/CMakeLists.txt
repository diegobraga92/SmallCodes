add_executable(bounded_blocking_queue main.cpp)
add_test(NAME bounded_blocking_queue COMMAND bounded_blocking_queue --selftest)
