add_executable(circuit_breaker main.cpp)
add_test(NAME circuit_breaker COMMAND circuit_breaker --selftest)
