/// @file
/// Type-Length-Value binary codec: big-endian type/length headers, strict
/// bounds checking on decode, and round-trip tests.
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <vector>

namespace ladder {

struct Record {
    std::uint16_t type;
    std::vector<std::uint8_t> value;

    bool operator==(const Record&) const = default;
};

[[nodiscard]] std::vector<std::uint8_t> encode(const std::vector<Record>& records) {
    std::vector<std::uint8_t> out;
    for (const auto& record : records) {
        if (record.value.size() > 0xFFFFu) {
            throw std::invalid_argument("record value exceeds 65535 bytes");
        }
        const auto length = static_cast<std::uint16_t>(record.value.size());
        out.push_back(static_cast<std::uint8_t>(record.type >> 8));
        out.push_back(static_cast<std::uint8_t>(record.type & 0xFF));
        out.push_back(static_cast<std::uint8_t>(length >> 8));
        out.push_back(static_cast<std::uint8_t>(length & 0xFF));
        out.insert(out.end(), record.value.begin(), record.value.end());
    }
    return out;
}

[[nodiscard]] std::optional<std::vector<Record>> decode(std::span<const std::uint8_t> bytes) {
    std::vector<Record> records;
    std::size_t offset = 0;
    while (offset < bytes.size()) {
        if (bytes.size() - offset < 4) {
            return std::nullopt;  // truncated header
        }
        const std::uint16_t type = static_cast<std::uint16_t>(
            (static_cast<std::uint16_t>(bytes[offset]) << 8) | bytes[offset + 1]);
        const std::uint16_t length = static_cast<std::uint16_t>(
            (static_cast<std::uint16_t>(bytes[offset + 2]) << 8) | bytes[offset + 3]);
        offset += 4;
        if (bytes.size() - offset < length) {
            return std::nullopt;  // truncated payload
        }
        Record record;
        record.type = type;
        record.value.assign(bytes.begin() + static_cast<std::ptrdiff_t>(offset),
                            bytes.begin() + static_cast<std::ptrdiff_t>(offset + length));
        records.push_back(std::move(record));
        offset += length;
    }
    return records;
}

}  // namespace ladder

int main() {
    using ladder::Record;

    // Empty stream round-trips.
    assert(ladder::encode({}).empty());
    const auto empty = ladder::decode({});
    assert(empty.has_value() && empty->empty());

    const std::vector<Record> records = {
        {0x0001, {0xDE, 0xAD, 0xBE, 0xEF}},
        {0x0102, {'h', 'i'}},
        {0xFFFF, {}},
    };
    const auto bytes = ladder::encode(records);

    // Header is big-endian: type 1 = 00 01, length 4 = 00 04.
    assert(bytes[0] == 0x00 && bytes[1] == 0x01);
    assert(bytes[2] == 0x00 && bytes[3] == 0x04);
    assert(bytes[4] == 0xDE && bytes[7] == 0xEF);

    const auto decoded = ladder::decode(bytes);
    assert(decoded.has_value());
    assert(*decoded == records);

    // Truncated header.
    assert(!ladder::decode(std::span<const std::uint8_t>(bytes.data(), 3)).has_value());
    // Truncated payload: claim length 10 with only 4 bytes left.
    const std::vector<std::uint8_t> bad_length = {0x00, 0x01, 0x00, 0x0A, 1, 2, 3, 4};
    assert(!ladder::decode(bad_length).has_value());
    // Valid record followed by garbage half-header.
    std::vector<std::uint8_t> trailing = bytes;
    trailing.push_back(0x00);
    trailing.push_back(0x01);
    assert(!ladder::decode(trailing).has_value());
    return 0;
}