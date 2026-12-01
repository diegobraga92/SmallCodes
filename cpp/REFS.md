# Reference-only material (never numbered)

Not everything in `cpp/examples/` deserves a number in the ladder. The rule is simple:

> An item gets a number when a candidate can build it from an empty file in one sitting,
> on this machine, with no code generation and no platform-specific toolchain.

These files fail that test — they need `protoc`, a Windows SDK, a POSIX-only service
manager, or a third-party HTTP stack that is not installed here. They are still useful as
*reading*, and several are the seed for a numbered item (the INDEX records which).

## Excluded, with the reason

| File | Why it is not an item | Reading value |
|------|-----------------------|---------------|
| `examples/auth_client.cpp` | Needs `curl`, `gnutls` and `jwt-cpp`; three system libraries, none vendored here. | How a real auth client composes TLS + JWT + JSON. |
| `examples/protobuf.cpp`, `examples/*.proto` | Requires `protoc` code generation before it compiles; the artefact would be the generated code, not the exercise. | Wire format, `optional`/`repeated`, versioning. |
| `examples/oauth2_no_pkce.cpp` | Deliberately the *wrong* OAuth flow — useful to read, harmful to memorise as a pattern. | Why PKCE exists; what an attacker does without it. |
| `examples/windows_service.cpp` | Win32 service control manager only. | `SERVICE_TABLE_ENTRY`, stop-handling, `#ifdef _WIN32` structure. |
| `examples/windows_map_smb.cpp` | Win32 memory-mapped SMB share. | `CreateFileMapping`/`MapViewOfFile` lifecycle. |
| `examples/windows_com_map_smb.cpp` | Win32 COM + SMB. | COM ref-counting, `CoInitializeEx`, `IUnknown`. |
| `examples/image_parser.cpp`, `examples/image_processing.cpp` | Fragments with no build target and no test; would need a real image format to be an exercise. | Pixel-buffer ownership, stride, `memcpy` overlap. |
| `examples/singleton.cpp` | One-screen demonstration of Meyers singleton; too small for a number. | Thread-safe static initialisation. |
| `examples/thread_watchdog.cpp` | A fragment; the timer item is `028 --- timer_heap_scheduler` and takes `watchdog.cpp` as its seed. | Supervision loops, `sleep_for` vs condition variables. |
| `examples/Performance/*` (except the seeds listed in the INDEX) | Micro-benchmarks in isolation: `memcpy`, `memset`, `simd`, `bit_manipulation`, `cache_opt`, `deadlock_demo`, `lockfree`, `logger`, `monitor_cv`, `polymorphism`, `allocator_minimal`, `spsc_ring_buffer_with_condvar`, `pimpl`, `singleton`. | Each maps to a drill (`D14`, `X08`, `P02`) rather than an artefact. |
| `practices/auto_car/` | A complete CMake **and** Bazel project, kept as a worked example. `bazel` is not installed here, and it is a codebase to read, not an exercise to write. | Layered CMake targets, `BUILD.bazel` equivalence, test layout. |
| `algorithms/` | Nine topic folders, mostly Python and Java. The four C++ topics became `012`–`015`. | Side-by-side algorithm notes in other languages. |
| `refreshers/*.cpp` | Chapter-length treatments used by `theory_drills.md`; numbering them would duplicate the drill track. | The theory source every drill points at. |

## Seeds that *did* become items

For completeness, so a reader does not think these were missed. This table is not hand-maintained:
it is the `source` column of `catalog/ladder.toml` for every implemented row, so the two cannot drift
apart again.

| Seed | Item |
|------|------|
| `refreshers/09_move_and_copyelision.cpp` | 001 |
| `examples/Performance/file_raii.cpp`, `Performance/ffi_raii_inference_handle.cpp` | 002 |
| `refreshers/24_exceptions.cpp` | 004 |
| `examples/ptr_wrapper.cpp`, `Performance/shared_ptr.cpp` | 005 |
| `refreshers/12_modern_utilities.cpp` | 006 |
| `examples/generic_container.cpp` | 007 |
| `refreshers/08_containers.cpp` | 008, 009 |
| `examples/circ_buffer.cpp`, `Performance/circ_buf_thread_safe.cpp` | 010 |
| `examples/file_int_iter.cpp` | 016 |
| `refreshers/23_advanced_templates.cpp` | 019 |
| `examples/template_sfinae.cpp` | 020 |
| `examples/factory.cpp` | 021 |
| `refreshers/31_advanced_concurrency.cpp` | 023 |
| `examples/Performance/queue_thread_safe.cpp`, `examples/thread_queue.cpp` | 024 |
| `examples/thread_pool.cpp` | 025 |
| `examples/request_queue.cpp` | 026 |
| `examples/observer.cpp`, `examples/event_dispatcher.cpp` | 027 |
| `examples/watchdog.cpp`, `Performance/monitor_cv_adv.cpp` | 028 |
| `examples/Performance/spsc_ring_buffer.cpp`, `Performance/lockfree_cas.cpp` | 029 |
| `examples/bin_parser.cpp`, `examples/packet_receiver.cpp/.hpp` | 030 |
| `refreshers/22_network_ipc.cpp` | 031 |

Ten of the implemented rows have no seed at all -- `003`, `011`--`015`, `017`, `018`, `022` and `032`
were written for this ladder, and the README of each says so under Provenance. The `planned` rows
already carry their seeds in the manifest (`035`, `036`, `040`, `042`, `043`); they are not listed here
until the directory exists, because an item that is still `planned` has not become anything yet.

Everything above is reading material. The ladder itself is `000 --- INDEX.md`.
