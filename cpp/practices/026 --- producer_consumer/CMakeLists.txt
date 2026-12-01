add_executable(producer_consumer main.cpp)
add_test(NAME producer_consumer COMMAND producer_consumer --selftest)
