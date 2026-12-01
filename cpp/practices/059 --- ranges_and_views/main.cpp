#include <algorithm>
#include <cstdio>
#include <ranges>
#include <string_view>
#include <vector>

namespace ladder {
std::vector<int> even_squares(const std::vector<int>& input) {
    auto view = input
        | std::views::filter([](int value) { return value % 2 == 0; })
        | std::views::transform([](int value) { return value * value; });
    return {view.begin(), view.end()};
}
std::vector<int> first_sorted(const std::vector<int>& input, std::size_t n) {
    auto view = input | std::views::filter([](int value) { return value > 0; });
    std::vector<int> out{view.begin(), view.end()};
    std::sort(out.begin(), out.end());
    if (out.size() > n) out.resize(n);
    return out;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::even_squares({1, 2, 3, 4, 5}) == std::vector<int>({4, 16}), "filter and transform");
    check(ladder::first_sorted({3, -1, 1, 2}, 2) == std::vector<int>({1, 2}), "filter sort and take");
    check(ladder::even_squares({}).empty(), "empty range");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("{1,2,3,4,5} -> even squares {4,16}");
    return status;
}
