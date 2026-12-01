add_executable(arena_allocator main.cpp)
add_test(NAME arena_allocator COMMAND arena_allocator --selftest)
