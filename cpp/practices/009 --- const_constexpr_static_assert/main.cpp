#include <array>
#include <cstddef>
#include <cstdio>
#include <string_view>

namespace ladder {
constexpr int factorial(int n) { return n <= 1 ? 1 : n * factorial(n - 1); }
constexpr std::array<int, 5> squares() {
    std::array<int, 5> out{};
    for (std::size_t i = 0; i < out.size(); ++i) out[i] = static_cast<int>((i + 1) * (i + 1));
    return out;
}
template <int N>
struct FixedSize {
    static_assert(N > 0, "N must be positive");
    static constexpr int value = N;
};
}  // namespace ladder

static_assert(ladder::factorial(5) == 120);
static_assert(ladder::squares()[4] == 25);
static_assert(ladder::FixedSize<3>::value == 3);

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    constexpr auto sq = ladder::squares();
    check(sq[0] == 1 && sq[3] == 16, "constexpr array");
    check(ladder::factorial(6) == 720, "factorial");
    check(ladder::FixedSize<7>::value == 7, "fixed size");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("6! = 720, computed at compile time");
    return status;
}
