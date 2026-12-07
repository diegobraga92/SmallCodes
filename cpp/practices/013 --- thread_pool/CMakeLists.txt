add_library(thread_pool thread_pool.cpp)
target_include_directories(thread_pool PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})
target_link_libraries(thread_pool PUBLIC Threads::Threads)

add_executable(thread_pool_demo main.cpp)
target_link_libraries(thread_pool_demo PRIVATE thread_pool)

ladder_add_gtest_test(thread_pool_tests tests.cpp)
target_link_libraries(thread_pool_tests PRIVATE thread_pool)
