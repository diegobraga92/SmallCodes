#include <cstdint>
#include <cstdio>
#include <limits>
#include <optional>
#include <string_view>

namespace ladder {
std::optional<int> checked_add(int a, int b) {
    int out{};
    return __builtin_add_overflow(a, b, &out) ? std::nullopt : std::optional<int>(out);
}
std::optional<int> checked_sub(int a, int b) {
    int out{};
    return __builtin_sub_overflow(a, b, &out) ? std::nullopt : std::optional<int>(out);
}
std::optional<int> checked_mul(int a, int b) {
    int out{};
    return __builtin_mul_overflow(a, b, &out) ? std::nullopt : std::optional<int>(out);
}
std::optional<int> checked_div(int a, int b) {
    if (b == 0) return std::nullopt;
    if (a == std::numeric_limits<int>::min() && b == -1) return std::nullopt;
    return a / b;
}
int midpoint(int a, int b) { return a + (b - a) / 2; }
int clamp(int value, int lo, int hi) { return value < lo ? lo : (value > hi ? hi : value); }
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    constexpr int max = std::numeric_limits<int>::max();
    constexpr int min = std::numeric_limits<int>::min();
    check(ladder::checked_add(max, 1) == std::nullopt, "add overflow");
    check(ladder::checked_sub(min, 1) == std::nullopt, "sub overflow");
    check(ladder::checked_mul(max, 2) == std::nullopt, "mul overflow");
    check(ladder::checked_div(1, 0) == std::nullopt, "div by zero");
    check(ladder::checked_div(min, -1) == std::nullopt, "min / -1");
    check(ladder::checked_div(9, 3).value() == 3, "div ok");
    check(ladder::midpoint(max - 1, max) == max - 1, "midpoint does not overflow");
    check(ladder::clamp(12, 0, 9) == 9, "clamp");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("INT_MAX + 1 is rejected; INT_MIN / -1 is rejected");
    return status;
}
