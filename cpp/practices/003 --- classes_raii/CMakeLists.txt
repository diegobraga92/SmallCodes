add_library(classes_raii classes_raii.cpp)
target_include_directories(classes_raii PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(classes_raii_demo main.cpp)
target_link_libraries(classes_raii_demo PRIVATE classes_raii)

ladder_add_gtest_test(classes_raii_tests tests.cpp)
target_link_libraries(classes_raii_tests PRIVATE classes_raii)
