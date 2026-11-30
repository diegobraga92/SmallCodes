# Reference-only material (never numbered)

Not everything in `cpp/Examples/` deserves a number in the ladder. The rule is simple:

> An item gets a number when a candidate can build it from an empty file in one sitting,
> on this machine, with no code generation and no platform-specific toolchain.

These files fail that test — they need `protoc`, a Windows SDK, a POSIX-only service
manager, or a third-party HTTP stack that is not installed here. They are still useful as
*reading*, and several are the seed for a numbered item (the INDEX records which).

## Excluded, with the reason

| File | Why it is not an item | Reading value |
|------|-----------------------|---------------|
| `Examples/auth_client.cpp` | Needs `curl`, `gnutls` and `jwt-cpp`; three system libraries, none vendored here. | How a real auth client composes TLS + JWT + JSON. |
| `Examples/protobuf.cpp`, `Examples/*.proto` | Requires `protoc` code generation before it compiles; the artefact would be the generated code, not the exercise. | Wire format, `optional`/`repeated`, versioning. |
| `Examples/oauth2_no_pkce.cpp` | Deliberately the *wrong* OAuth flow — useful to read, harmful to memorise as a pattern. | Why PKCE exists; what an attacker does without it. |
| `Examples/windows_service.cpp` | Win32 service control manager only. | `SERVICE_TABLE_ENTRY`, stop-handling, `#ifdef _WIN32` structure. |
| `Examples/windows_map_smb.cpp` | Win32 memory-mapped SMB share. | `CreateFileMapping`/`MapViewOfFile` lifecycle. |
| `Examples/windows_com_map_smb.cpp` | Win32 COM + SMB. | COM ref-counting, `CoInitializeEx`, `IUnknown`. |
| `Examples/image_parser.cpp`, `Examples/image_processing.cpp` | Fragments with no build target and no test; would need a real image format to be an exercise. | Pixel-buffer ownership, stride, `memcpy` overlap. |
| `Examples/singleton.cpp` | One-screen demonstration of Meyers singleton; too small for a number. | Thread-safe static initialisation. |
| `Examples/thread_watchdog.cpp` | A fragment; the timer item is `026 --- timer_heap_scheduler` and takes `watchdog.cpp` as its seed. | Supervision loops, `sleep_for` vs condition variables. |
| `Examples/Performance/*` (except the seeds listed in the INDEX) | Micro-benchmarks in isolation: `memcpy`, `memset`, `simd`, `bit_manipulation`, `cache_opt`, `deadlock_demo`, `lockfree`, `logger`, `monitor_cv`, `polymorphism`, `allocator_minimal`, `spsc_ring_buffer_with_condvar`, `pimpl`, `singleton`. | Each maps to a drill (`D14`, `X08`, `P02`) rather than an artefact. |
| `interviewing/auto_car/` | A complete CMake **and** Bazel project, kept as a worked example. `bazel` is not installed here, and it is a codebase to read, not an exercise to write. | Layered CMake targets, `BUILD.bazel` equivalence, test layout. |
| `Algorithms/` | Nine topic folders, mostly Python and Java. The four C++ topics became `012`–`015`. | Side-by-side algorithm notes in other languages. |
| `Refreshers/*.cpp` | Chapter-length treatments used by `theory_drills.md`; numbering them would duplicate the drill track. | The theory source every drill points at. |

## Seeds that *did* become items

For completeness, so a reader does not think these were missed:

| Seed | Item |
|------|------|
| `Examples/Performance/file_raii.cpp`, `ffi_raii_inference_handle.cpp` | 002 |
| `Examples/ptr_wrapper.cpp`, `Performance/shared_ptr.cpp` | 005 |
| `Examples/generic_container.cpp` | 007 |
| `Examples/circ_buffer.cpp`, `Performance/circ_buf_thread_safe.cpp` | 010 |
| `Examples/file_int_iter.cpp` | 016 |
| `Examples/template_sfinae.cpp` | 018 |
| `Examples/factory.cpp`, `observer.cpp` | 019, 025 |
| `Examples/thread_pool.cpp` | 023 |
| `Examples/Performance/queue_thread_safe.cpp`, `thread_queue.cpp` | 022 |
| `Examples/request_queue.cpp` | 024 |
| `Examples/watchdog.cpp`, `Performance/monitor_cv_adv.cpp` | 026 |
| `Examples/Performance/spsc_ring_buffer.cpp`, `lockfree_cas.cpp` | 027 |
| `Examples/bin_parser.cpp`, `packet_receiver.cpp/.hpp` | 028 |
| `Examples/Performance/allocator_arena.cpp`, `allocator_pool.cpp` | 034 |

Everything above is reading material. The ladder itself is `000 --- INDEX.md`.
