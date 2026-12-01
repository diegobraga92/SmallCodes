add_executable(event_bus_observer main.cpp)
add_test(NAME event_bus_observer COMMAND event_bus_observer --selftest)
