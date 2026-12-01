cmake_minimum_required(VERSION 3.16)
project(vehicle_experience_service LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

add_library(vehicle_service
    src/trip_state_machine.cpp
    src/vehicle_service.cpp
)

target_include_directories(vehicle_service PUBLIC include)

# Warnings help catch mistakes early. They are not a substitute for tests.
if (CMAKE_CXX_COMPILER_ID MATCHES "GNU|Clang")
    target_compile_options(vehicle_service PRIVATE
        -Wall -Wextra -Wpedantic
    )
endif()

add_executable(vehicle_service_demo src/main.cpp)
target_link_libraries(vehicle_service_demo PRIVATE vehicle_service)

include(CTest)
option(BUILD_TESTING "Build GoogleTest tests when GoogleTest is available" ON)

if (BUILD_TESTING)
    find_package(GTest QUIET)
    if (GTest_FOUND)
        add_executable(vehicle_service_tests
            tests/trip_state_machine_test.cpp
            tests/retry_policy_test.cpp
            tests/event_queue_test.cpp
        )
        target_link_libraries(vehicle_service_tests
            PRIVATE vehicle_service GTest::gtest_main
        )
        include(GoogleTest)
        gtest_discover_tests(vehicle_service_tests)
    else()
        message(STATUS "GoogleTest not found: skipping unit-test executable")
    endif()
endif()
