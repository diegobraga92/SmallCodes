add_library(ranges_views ranges_views.cpp)
target_include_directories(ranges_views PUBLIC ${CMAKE_CURRENT_SOURCE_DIR})

add_executable(ranges_views_demo main.cpp)
target_link_libraries(ranges_views_demo PRIVATE ranges_views)

ladder_add_gtest_test(ranges_views_tests tests.cpp)
target_link_libraries(ranges_views_tests PRIVATE ranges_views)
