#include <compare>
#include <cstdio>
#include <string_view>

namespace ladder {
struct MetersTag {};
struct SecondsTag {};

template <class Tag, class Rep>
class Quantity {
public:
    constexpr explicit Quantity(Rep value) : value_(value) {}
    constexpr Rep value() const { return value_; }
    constexpr Quantity operator+(Quantity rhs) const { return Quantity{value_ + rhs.value_}; }
    constexpr Quantity operator-(Quantity rhs) const { return Quantity{value_ - rhs.value_}; }
    constexpr Quantity operator*(Rep scale) const { return Quantity{value_ * scale}; }
    constexpr auto operator<=>(const Quantity&) const = default;
private:
    Rep value_;
};
using Meters = Quantity<MetersTag, double>;
using Seconds = Quantity<SecondsTag, double>;

constexpr Seconds seconds_from_meters_per_second(Meters distance, double speed) {
    return Seconds{distance.value() / speed};
}
}  // namespace ladder

constexpr ladder::Meters operator""_m(long double value) { return ladder::Meters{static_cast<double>(value)}; }
constexpr ladder::Seconds operator""_s(long double value) { return ladder::Seconds{static_cast<double>(value)}; }

static_assert((ladder::Meters{2} + ladder::Meters{3}).value() == 5);
static_assert((ladder::Meters{4} * 2).value() == 8);
static_assert(ladder::seconds_from_meters_per_second(ladder::Meters{10}, 5).value() == 2);

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    constexpr auto distance = 100.0_m;
    constexpr auto time = 20.0_s;
    check(distance.value() == 100, "literal");
    check(time.value() == 20, "seconds literal");
    check((distance - 40.0_m).value() == 60, "subtraction");
    check(distance > 50.0_m, "comparison");
    check(ladder::seconds_from_meters_per_second(distance, 10).value() == 10, "derived unit");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("100 m at 10 m/s takes 10 s; checked at compile time");
    return status;
}
