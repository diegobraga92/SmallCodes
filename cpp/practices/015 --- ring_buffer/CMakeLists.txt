add_executable(ring_buffer main.cpp)
add_test(NAME ring_buffer COMMAND ring_buffer --selftest)
