# C++ labs

Reference-only material that needs a platform SDK or an external library. These entries are deliberately not numbered: they do not promise a self-contained test.

| Lab | Topic |
|-----|-------|
| [POSIX files and processes](<01_posix_file_and_process>) | open/read/write, fork/exec, waitpid, exit codes, and close-on-exec. Requires a POSIX host. |
| [mmap and buffered I/O](<02_mmap_and_io>) | mmap, msync, page alignment, and when a buffered read beats a mapping. |
| [Signals and timeouts](<03_signals_and_timeouts>) | sigaction, EINTR, alarm/timerfd, and async-signal-safe logging. |
| [IPC: pipes and sockets](<04_ipc_pipes_and_sockets>) | pipe, socketpair, UNIX-domain sockets, non-blocking I/O and poll. |
| [GoogleTest, GMock, property tests and fuzzing](<05_gtest_gmock_property_fuzz>) | External test frameworks and libFuzzer; needs packages that are intentionally not project dependencies. |
| [Build matrix and packaging](<06_build_matrix_and_packaging>) | GCC/Clang, Debug/Release, install rules, pkg-config and a package recipe. |
| [C++ modules](<07_cpp_modules>) | module interfaces, partitions and the current compiler support matrix. |
| [SIMD and benchmarking](<08_simd_and_benchmarks>) | std::experimental::simd or intrinsics, alignment, cache effects and honest measurement. |
| [Win32 and MFC](<09_win32_and_mfc>) | HWND message loops, COM basics, and the MFC document/view model on Windows. |
| [Protobuf, HTTP and TLS](<10_protobuf_http_tls>) | schema evolution, an HTTP client stack and certificate verification; needs external libraries. |
