add_executable(expression_evaluator main.cpp)
add_test(NAME expression_evaluator COMMAND expression_evaluator --selftest)
