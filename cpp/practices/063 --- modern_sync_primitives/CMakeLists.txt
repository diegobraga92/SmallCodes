add_executable(modern_sync_primitives main.cpp)
add_test(NAME modern_sync_primitives COMMAND modern_sync_primitives --selftest)
