add_executable(minimal_unique_ptr main.cpp)
add_test(NAME minimal_unique_ptr COMMAND minimal_unique_ptr --selftest)
