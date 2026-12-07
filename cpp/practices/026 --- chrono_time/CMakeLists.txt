add_library(chrono_time chrono_time.cpp)
target_include_directories(chrono_time PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(chrono_time_demo main.cpp)
target_link_libraries(chrono_time_demo PRIVATE chrono_time)

ladder_add_gtest_test(chrono_time_tests tests.cpp)
target_link_libraries(chrono_time_tests PRIVATE chrono_time)
