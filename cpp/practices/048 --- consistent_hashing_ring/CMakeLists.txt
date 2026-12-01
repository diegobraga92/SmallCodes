add_executable(consistent_hashing_ring main.cpp)
add_test(NAME consistent_hashing_ring COMMAND consistent_hashing_ring --selftest)
