add_executable(stl_compatible_iterator main.cpp)
add_test(NAME stl_compatible_iterator COMMAND stl_compatible_iterator --selftest)
