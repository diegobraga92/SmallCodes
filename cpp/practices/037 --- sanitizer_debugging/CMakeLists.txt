add_executable(sanitizer_debugging main.cpp)
add_test(NAME sanitizer_debugging COMMAND sanitizer_debugging --selftest)
