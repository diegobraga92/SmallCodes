cmake_minimum_required(VERSION 3.20)
project(cpp_practice_ladder CXX)

# ---------------------------------------------------------------------------
# One umbrella project over every numbered item: `NNN --- slug/`.
#
#   cmake -S cpp/practices -B cpp/practices/build
#   cmake --build cpp/practices/build -j
#   ctest --test-dir cpp/practices/build --output-on-failure
#
# Items are discovered, not listed: a directory named `NNN --- slug` that
# contains a CMakeLists.txt is picked up automatically, in number order.
# `extended/` and `labs/` are intentionally outside this main 60-minute build.
# ---------------------------------------------------------------------------

set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)

if(NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    set(CMAKE_BUILD_TYPE Debug CACHE STRING "Build type" FORCE)
endif()

option(LADDER_SANITIZE "Build with ASan+UBSan (used by 046)" OFF)
if(LADDER_SANITIZE)
    add_compile_options(-fsanitize=address,undefined -fno-omit-frame-pointer)
    add_link_options(-fsanitize=address,undefined)
    # GCC has no __SANITIZE_UNDEFINED__, so item 046 reads this define to know UBSan is on.
    add_compile_definitions(LADDER_SANITIZE=1)
endif()

add_compile_options(-Wall -Wextra -Wpedantic)

enable_testing()

find_package(Threads REQUIRED)

# ---------------------------------------------------------------------------
# GoogleTest infrastructure.
#
# GoogleTest is available system-wide in this environment (GTestConfig.cmake is
# installed). An item that has been migrated to the multi-file shape declares a
# library for its implementation plus a test target built by
#
#     ladder_add_gtest_test(<slug>_tests tests.cpp)
#
# which links GTest::gtest_main and registers every TEST() with CTest through
# gtest_discover_tests().  Each case is prefixed with the target name, so
#
#     ctest --test-dir build -R '^<slug>' --output-on-failure
#
# runs exactly one item's suite.  Items not yet migrated keep their single-file
# `add_executable(<slug> main.cpp)` + `add_test(... --selftest)` shape; both are
# accepted by the umbrella and by ctest.
# ---------------------------------------------------------------------------
find_package(GTest QUIET)
if(GTest_FOUND)
    include(GoogleTest)
endif()

function(ladder_add_gtest_test target)
    add_executable(${target} ${ARGN})
    if(GTest_FOUND)
        target_link_libraries(${target} PRIVATE GTest::gtest_main)
        gtest_discover_tests(${target} TEST_PREFIX "${target}.")
    else()
        message(WARNING "GoogleTest not found: '${target}' is built without a test main()")
    endif()
endfunction()

file(GLOB ladder_dirs RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}"
     "${CMAKE_CURRENT_SOURCE_DIR}/[0-9][0-9][0-9] --- *")
list(SORT ladder_dirs)

set(ladder_count 0)
foreach(dir IN LISTS ladder_dirs)
    if(NOT IS_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}/${dir}")
        continue()
    endif()
    if(NOT EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/${dir}/CMakeLists.txt")
        message(WARNING "ladder item '${dir}' has no CMakeLists.txt - skipped")
        continue()
    endif()
    add_subdirectory("${dir}" "build/${dir}")
    math(EXPR ladder_count "${ladder_count} + 1")
endforeach()

message(STATUS "C++ ladder: ${ladder_count} item(s) configured")
