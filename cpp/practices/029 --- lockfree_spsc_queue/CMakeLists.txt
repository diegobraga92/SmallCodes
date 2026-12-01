add_executable(lockfree_spsc_queue main.cpp)
add_test(NAME lockfree_spsc_queue COMMAND lockfree_spsc_queue --selftest)
