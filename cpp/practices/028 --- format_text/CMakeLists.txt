add_library(format_text format_text.cpp)
target_include_directories(format_text PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(format_text_demo main.cpp)
target_link_libraries(format_text_demo PRIVATE format_text)

ladder_add_gtest_test(format_text_tests tests.cpp)
target_link_libraries(format_text_tests PRIVATE format_text)
