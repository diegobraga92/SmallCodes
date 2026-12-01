add_executable(thread_pool main.cpp)
add_test(NAME thread_pool COMMAND thread_pool --selftest)
