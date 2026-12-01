add_executable(regex_log_parser main.cpp)
add_test(NAME regex_log_parser COMMAND regex_log_parser --selftest)
