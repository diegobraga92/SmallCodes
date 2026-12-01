add_executable(safe_division_expected main.cpp)
add_test(NAME safe_division_expected COMMAND safe_division_expected --selftest)
