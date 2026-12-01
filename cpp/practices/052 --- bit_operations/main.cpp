#include <bit>
#include <cstdint>
#include <cstdio>
#include <string_view>

namespace ladder {
int popcount(std::uint32_t value) {
    int n = 0;
    while (value) { value &= value - 1; ++n; }
    return n;
}
bool is_power_of_two(std::uint32_t value) { return value != 0 && (value & (value - 1)) == 0; }
std::uint32_t reverse_bits(std::uint32_t value) {
    std::uint32_t out = 0;
    for (int i = 0; i < 32; ++i) { out = (out << 1) | (value & 1u); value >>= 1; }
    return out;
}
std::uint32_t pack_rgb(std::uint8_t r, std::uint8_t g, std::uint8_t b) {
    return (std::uint32_t{r} << 16) | (std::uint32_t{g} << 8) | b;
}
struct Rgb { std::uint8_t r, g, b; };
Rgb unpack_rgb(std::uint32_t value) {
    return {static_cast<std::uint8_t>((value >> 16) & 0xff),
            static_cast<std::uint8_t>((value >> 8) & 0xff),
            static_cast<std::uint8_t>(value & 0xff)};
}
enum class Permission : unsigned { read = 1u << 0, write = 1u << 1, exec = 1u << 2 };
constexpr Permission operator|(Permission a, Permission b) {
    return static_cast<Permission>(static_cast<unsigned>(a) | static_cast<unsigned>(b));
}
constexpr bool has_flag(Permission set, Permission flag) {
    return (static_cast<unsigned>(set) & static_cast<unsigned>(flag)) != 0;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::popcount(0b101101) == 4, "popcount");
    check(ladder::is_power_of_two(64), "power of two");
    check(!ladder::is_power_of_two(0), "zero is not a power of two");
    check(ladder::reverse_bits(1u) == 0x80000000u, "reverse");
    auto rgb = ladder::unpack_rgb(ladder::pack_rgb(1, 2, 3));
    check(rgb.r == 1 && rgb.g == 2 && rgb.b == 3, "rgb round trip");
    const auto perms = ladder::Permission::read | ladder::Permission::exec;
    check(ladder::has_flag(perms, ladder::Permission::read), "flag set");
    check(!ladder::has_flag(perms, ladder::Permission::write), "flag clear");
    const float f = 1.5f;
    check(std::bit_cast<std::uint32_t>(f) == 0x3fc00000u, "bit_cast");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("popcount(0b101101) = 4; rgb(1,2,3) = 0x010203");
    return status;
}
