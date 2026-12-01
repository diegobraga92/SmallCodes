add_executable(dlopen_and_abi main.cpp)
add_test(NAME dlopen_and_abi COMMAND dlopen_and_abi --selftest)
target_link_libraries(dlopen_and_abi PRIVATE ${CMAKE_DL_LIBS})
