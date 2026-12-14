# 020 — TLV binary codec

**Time:** 45 min · **Topics:** binary protocols, endianness, bounds checking, `std::span`

## Problem

Implement a Type-Length-Value codec for `ladder::Record`:

- Wire format per record: 2-byte big-endian `type`, 2-byte big-endian `length`,
  then `length` raw payload bytes.
- `encode(records)` concatenates records; reject payloads over 65535 bytes.
- `decode(bytes)` returns `std::optional<std::vector<Record>>`; it returns
  `std::nullopt` on a truncated header, a truncated payload, or any leftover
  trailing bytes that cannot form a record.
- Empty input decodes to an empty vector; empty payloads are valid records.

## Follow-ups

- How do you make the decoder resistant to malicious length fields (memory
  amplification) in a networked protocol?
- Why is big-endian (network byte order) conventional for wire formats?
- How would you add a version field or a checksum to the frame?

## Deliverable

Implement `encode`/`decode` in `main.cpp` (the complete self-checking reference is in `solution/main.cpp`), then:

```sh
cd "cpp/practices/020 --- tlv_codec"
cmake -S . -B build && cmake --build build -j
# reference implementation and checks:
cd solution && cmake -S . -B build && cmake --build build -j
ctest --test-dir build --output-on-failure
./build/tlv_codec
```

## Reference

The root is the starter (`main.cpp`); the complete self-checking reference lives
in `solution/`. Attempt the drill before opening it.
