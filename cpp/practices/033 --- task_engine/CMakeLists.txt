add_library(task_engine task_engine.cpp)
target_include_directories(task_engine PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(task_engine_demo main.cpp)
target_link_libraries(task_engine_demo PRIVATE task_engine Threads::Threads)

ladder_add_gtest_test(task_engine_tests tests.cpp)
target_link_libraries(task_engine_tests PRIVATE task_engine Threads::Threads)
