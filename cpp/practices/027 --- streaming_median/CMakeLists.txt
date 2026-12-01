add_executable(streaming_median main.cpp)
add_test(NAME streaming_median COMMAND streaming_median --selftest)
