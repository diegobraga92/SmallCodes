#include <algorithm>
#include <cmath>
#include <cstdio>
#include <iomanip>
#include <limits>
#include <optional>
#include <sstream>
#include <string>
#include <string_view>

namespace ladder {
bool approx_equal(double a, double b, double eps = 1e-9) {
    if (std::isnan(a) || std::isnan(b)) return false;
    if (std::isinf(a) || std::isinf(b)) return a == b;
    const double scale = std::max({1.0, std::abs(a), std::abs(b)});
    return std::abs(a - b) <= eps * scale;
}
std::optional<double> safe_divide(double a, double b) {
    if (b == 0.0) return std::nullopt;
    return a / b;
}
std::string fixed(double value, int precision) {
    std::ostringstream out;
    out << std::fixed << std::setprecision(precision) << value;
    return out.str();
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::approx_equal(0.1 + 0.2, 0.3), "epsilon comparison");
    check(!ladder::approx_equal(std::numeric_limits<double>::quiet_NaN(), 0.0), "NaN is not equal");
    check(ladder::approx_equal(std::numeric_limits<double>::infinity(), std::numeric_limits<double>::infinity()), "infinity equality");
    check(ladder::safe_divide(1.0, 0.0) == std::nullopt, "zero divisor");
    check(ladder::safe_divide(9.0, 3.0).value() == 3.0, "division");
    check(ladder::fixed(1.25, 1) == "1.2" || ladder::fixed(1.25, 1) == "1.3", "fixed formatting");
    check(ladder::fixed(2.0, 3) == "2.000", "fixed precision");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("0.1 + 0.2 is approximately 0.3; NaN compares unequal");
    return status;
}
