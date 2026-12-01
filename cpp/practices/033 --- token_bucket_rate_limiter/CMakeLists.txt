add_executable(token_bucket_rate_limiter main.cpp)
add_test(NAME token_bucket_rate_limiter COMMAND token_bucket_rate_limiter --selftest)
