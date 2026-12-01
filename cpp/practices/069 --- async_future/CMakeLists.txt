add_executable(async_future main.cpp)
add_test(NAME async_future COMMAND async_future --selftest)
