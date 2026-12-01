add_executable(testing_toolkit main.cpp)
add_test(NAME testing_toolkit COMMAND testing_toolkit --selftest)
