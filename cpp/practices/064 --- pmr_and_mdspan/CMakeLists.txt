add_executable(pmr_and_mdspan main.cpp)
add_test(NAME pmr_and_mdspan COMMAND pmr_and_mdspan --selftest)
