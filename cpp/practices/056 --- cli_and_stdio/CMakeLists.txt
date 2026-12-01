add_executable(cli_and_stdio main.cpp)
add_test(NAME cli_and_stdio COMMAND cli_and_stdio --selftest)
