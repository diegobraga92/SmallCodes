#include <cstddef>
#include <cstdio>
#include <ostream>
#include <sstream>
#include <string_view>

namespace ladder {
struct Vec2 {
    double x{};
    double y{};
    Vec2 operator+(const Vec2& rhs) const { return {x + rhs.x, y + rhs.y}; }
    Vec2 operator-(const Vec2& rhs) const { return {x - rhs.x, y - rhs.y}; }
    Vec2 operator*(double k) const { return {x * k, y * k}; }
    bool operator==(const Vec2&) const = default;
    double operator[](std::size_t i) const { return i == 0 ? x : y; }
};
inline Vec2 operator*(double k, const Vec2& v) { return v * k; }
inline std::ostream& operator<<(std::ostream& os, const Vec2& v) {
    return os << '(' << v.x << ", " << v.y << ')';
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    const ladder::Vec2 a{1, 2}, b{3, 4};
    check((a + b) == (ladder::Vec2{4, 6}), "addition");
    check((b - a) == (ladder::Vec2{2, 2}), "subtraction");
    check((2 * a) == (ladder::Vec2{2, 4}), "scalar left");
    check(a[1] == 2, "index");
    std::ostringstream out;
    out << a;
    check(out.str() == "(1, 2)", "stream output");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("(1, 2) + (3, 4) = (4, 6)");
    return status;
}
