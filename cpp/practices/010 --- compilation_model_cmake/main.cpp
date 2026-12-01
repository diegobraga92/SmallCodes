#include "math_utils.hpp"
#include <cstdio>
#include <string_view>

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::triple(4) == 12, "triple uses inline constexpr scale");
    check(std::string_view(ladder::module_name) == "math_utils", "extern object");
    check(LADDER_MAX(3, 9) == 9, "preprocessor macro");
    check(ladder::kGnuCompiler == (__GNUC__ >= 1), "conditional compilation");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("three translation units linked: 4 * 3 = 12");
    return status;
}
