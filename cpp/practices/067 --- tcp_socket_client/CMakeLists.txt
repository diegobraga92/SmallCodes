add_executable(tcp_socket_client main.cpp)
add_test(NAME tcp_socket_client COMMAND tcp_socket_client --selftest)
