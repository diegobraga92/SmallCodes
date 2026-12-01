add_executable(threadsafe_counter main.cpp)
add_test(NAME threadsafe_counter COMMAND threadsafe_counter --selftest)
