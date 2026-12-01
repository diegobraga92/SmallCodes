add_executable(config_loader main.cpp)
add_test(NAME config_loader COMMAND config_loader --selftest)
