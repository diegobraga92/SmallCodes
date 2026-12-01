add_executable(refactor_bad_api main.cpp)
add_test(NAME refactor_bad_api COMMAND refactor_bad_api --selftest)
