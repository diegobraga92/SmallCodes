#include <cstddef>
#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
struct Rune { char32_t value{}; std::size_t width{}; };

std::optional<Rune> decode_one(std::string_view text, std::size_t pos) {
    if (pos >= text.size()) return std::nullopt;
    const auto first = static_cast<unsigned char>(text[pos]);
    if (first < 0x80) return Rune{first, 1};
    int extra = 0;
    char32_t value = 0;
    if ((first & 0xE0) == 0xC0) { extra = 1; value = first & 0x1F; }
    else if ((first & 0xF0) == 0xE0) { extra = 2; value = first & 0x0F; }
    else if ((first & 0xF8) == 0xF0) { extra = 3; value = first & 0x07; }
    else return std::nullopt;
    if (pos + static_cast<std::size_t>(extra) >= text.size()) return std::nullopt;
    for (int i = 1; i <= extra; ++i) {
        const auto byte = static_cast<unsigned char>(text[pos + static_cast<std::size_t>(i)]);
        if ((byte & 0xC0) != 0x80) return std::nullopt;
        value = (value << 6) | (byte & 0x3F);
    }
    if (value > 0x10FFFF || (value >= 0xD800 && value <= 0xDFFF)) return std::nullopt;
    return Rune{value, static_cast<std::size_t>(extra + 1)};
}
std::optional<std::vector<char32_t>> decode(std::string_view text) {
    std::vector<char32_t> out;
    for (std::size_t i = 0; i < text.size();) {
        auto rune = decode_one(text, i);
        if (!rune) return std::nullopt;
        out.push_back(rune->value);
        i += rune->width;
    }
    return out;
}
std::string encode(char32_t value) {
    std::string out;
    if (value <= 0x7F) out.push_back(static_cast<char>(value));
    else if (value <= 0x7FF) {
        out.push_back(static_cast<char>(0xC0 | (value >> 6)));
        out.push_back(static_cast<char>(0x80 | (value & 0x3F)));
    } else if (value <= 0xFFFF) {
        out.push_back(static_cast<char>(0xE0 | (value >> 12)));
        out.push_back(static_cast<char>(0x80 | ((value >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (value & 0x3F)));
    } else {
        out.push_back(static_cast<char>(0xF0 | (value >> 18)));
        out.push_back(static_cast<char>(0x80 | ((value >> 12) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | ((value >> 6) & 0x3F)));
        out.push_back(static_cast<char>(0x80 | (value & 0x3F)));
    }
    return out;
}
std::u8string as_u8(std::string_view text) {
    return std::u8string(reinterpret_cast<const char8_t*>(text.data()), text.size());
}
std::string from_u8(std::u8string_view text) {
    return std::string(reinterpret_cast<const char*>(text.data()), text.size());
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    const std::string text = "a" "\xC3\xA9" "\xE2\x98\x83";
    auto runes = ladder::decode(text);
    check(runes.has_value() && runes->size() == 3, "three code points");
    check(runes && (*runes)[1] == 0xE9 && (*runes)[2] == 0x2603, "decoded values");
    check(ladder::encode(0x1F600) == "\xF0\x9F\x98\x80", "four-byte encode");
    const std::string emoji = "\xF0\x9F\x98\x80";
    check(ladder::decode(emoji)->size() == 1, "emoji width");
    check(!ladder::decode("\xC3"), "truncated sequence rejected");
    check(ladder::from_u8(ladder::as_u8(text)) == text, "char8_t round trip");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("decoded a, e-acute and snowman; encoded a four-byte emoji");
    return status;
}
