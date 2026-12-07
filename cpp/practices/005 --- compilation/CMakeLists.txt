add_library(compilation compilation.cpp)
target_include_directories(compilation PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(compilation_demo main.cpp)
target_link_libraries(compilation_demo PRIVATE compilation)

ladder_add_gtest_test(compilation_tests tests.cpp)
target_link_libraries(compilation_tests PRIVATE compilation)
