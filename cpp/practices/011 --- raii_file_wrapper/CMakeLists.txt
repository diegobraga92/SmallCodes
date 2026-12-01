add_executable(raii_file_wrapper main.cpp)
add_test(NAME raii_file_wrapper COMMAND raii_file_wrapper --selftest)
