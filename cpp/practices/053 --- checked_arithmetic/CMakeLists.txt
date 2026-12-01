add_executable(checked_arithmetic main.cpp)
add_test(NAME checked_arithmetic COMMAND checked_arithmetic --selftest)
