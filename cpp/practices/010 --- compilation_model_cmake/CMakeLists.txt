add_executable(compilation_model_cmake main.cpp math_utils.cpp)
add_test(NAME compilation_model_cmake COMMAND compilation_model_cmake --selftest)
