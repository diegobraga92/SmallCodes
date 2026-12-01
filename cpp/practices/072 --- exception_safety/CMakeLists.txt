add_executable(exception_safety main.cpp)
add_test(NAME exception_safety COMMAND exception_safety --selftest)
