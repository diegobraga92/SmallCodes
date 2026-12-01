#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <type_traits>

namespace ladder::text {
struct Token { std::string value; };
std::string render(const Token& token) { return "token:" + token.value; }
}  // namespace ladder::text

namespace ladder {
std::string render(int value) { return "int:" + std::to_string(value); }
std::string render(double value) { return "double:" + std::to_string(value); }
std::string render(std::string_view value) { return "text:" + std::string(value); }

template <class T>
std::string render_via_adl(const T& value) {
    return render(value);
}
int describe(int base, int scale = 1) { return base * scale; }

class Port {
public:
    explicit Port(int value) : value_(value) {}
    int value() const { return value_; }
private:
    int value_;
};
std::optional<Port> maybe_port(int value) {
    if (value <= 0 || value > 65535) return std::nullopt;
    return Port{value};
}
static_assert(!std::is_convertible_v<int, Port>);
static_assert(std::is_constructible_v<Port, int>);
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::render(3) == "int:3", "int overload");
    check(ladder::render(2.5) == "double:2.500000", "double overload");
    check(ladder::render("hi") == "text:hi", "string_view overload");
    check(ladder::render_via_adl(ladder::text::Token{"x"}) == "token:x", "ADL");
    check(ladder::describe(4) == 4, "default argument");
    check(ladder::describe(4, 3) == 12, "explicit argument");
    check(ladder::maybe_port(8080)->value() == 8080, "optional and explicit");
    check(!ladder::maybe_port(0), "optional empty");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("overloads select int/double/text; ADL finds token rendering");
    return status;
}
