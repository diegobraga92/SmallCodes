add_executable(metrics_collector main.cpp)
add_test(NAME metrics_collector COMMAND metrics_collector --selftest)
