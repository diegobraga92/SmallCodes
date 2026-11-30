# Vehicle Experience Service — C++17 Interview Preparation

A small, educational C++17 project inspired by the *type* of work described in the
Zoox Vehicle Experience role. It is not Zoox source code and does not reproduce
its internal architecture.

The project demonstrates:
- A state machine for a trip lifecycle.
- Thread-safe state access.
- A thread-safe event queue and background worker.
- A bounded exponential retry policy.
- A Protobuf/gRPC service contract.
- GoogleTest unit tests.
- CMake and a minimal Bazel build file.

## Requirements

- C++17 compiler (GCC 9+, Clang 10+, or equivalent)
- CMake 3.16+
- GoogleTest (optional, for tests)

## Build and run

```bash
cmake -S . -B build
cmake --build build -j
./build/vehicle_service_demo
```

The demo uses only the C++ standard library.

## Run tests

If GoogleTest is installed and discoverable by CMake:

```bash
cmake -S . -B build -DBUILD_TESTING=ON
cmake --build build -j
ctest --test-dir build --output-on-failure
```

Some systems provide GoogleTest through a package manager; others require building
or installing it separately. The core demo does not require GoogleTest.

## Suggested study order

1. Read `trip_state_machine.h/.cpp`.
2. Reproduce the state machine without looking.
3. Read `retry_policy.h` and explain why retries must be bounded.
4. Read `event_queue.h` and explain the mutex/condition-variable protocol.
5. Read `vehicle_service.h/.cpp` and trace the worker-thread lifecycle.
6. Read the `.proto` file and explain schema compatibility.
7. Run and extend the tests.

## Important interview discussion points

- A mutex protects shared state; it does not automatically make an entire workflow atomic.
- Never hold a lock while doing slow network I/O.
- Retries should be bounded and should use timeouts/deadlines.
- Retrying a non-idempotent operation can duplicate side effects.
- A queue needs a clear shutdown protocol.
- A state machine should reject invalid transitions explicitly.
- A successful unit test does not prove a service is safe in production.

## What this project intentionally does not implement

- Actual gRPC networking or generated Protobuf C++ code.
- Durable persistence across process restarts.
- A production-grade logging/metrics stack.
- Real-time scheduling or safety-certified vehicle control.

These are useful follow-up topics, but the project keeps the core examples
small enough to understand and reproduce in an interview.
