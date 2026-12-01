add_executable(plugin_system_interfaces main.cpp)
add_test(NAME plugin_system_interfaces COMMAND plugin_system_interfaces --selftest)
