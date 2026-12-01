add_executable(domain_model_invariants main.cpp)
add_test(NAME domain_model_invariants COMMAND domain_model_invariants --selftest)
