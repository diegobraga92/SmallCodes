add_library(ring_buffer ring_buffer.cpp)
target_include_directories(ring_buffer PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(ring_buffer_demo main.cpp)
target_link_libraries(ring_buffer_demo PRIVATE ring_buffer)

ladder_add_gtest_test(ring_buffer_tests tests.cpp)
target_link_libraries(ring_buffer_tests PRIVATE ring_buffer)
