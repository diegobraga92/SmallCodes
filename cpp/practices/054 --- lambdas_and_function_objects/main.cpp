#include <cstdio>
#include <functional>
#include <initializer_list>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
std::function<int()> make_counter(int start = 0) {
    return [value = start]() mutable { return value++; };
}
template <class F, class G>
auto compose(F f, G g) {
    return [f = std::move(f), g = std::move(g)](auto value) { return f(g(value)); };
}
int apply_n(const std::function<int(int)>& f, int value, int n) {
    for (int i = 0; i < n; ++i) value = f(value);
    return value;
}
int sum_initializer(std::initializer_list<int> values) {
    int total = 0;
    for (int value : values) total += value;
    return total;
}
struct Point { int x; int y; };
Point make_point() { return {.x = 2, .y = 3}; }
class Accumulator {
public:
    void add(int value) { total_ += value; }
    int total() const { return total_; }
private:
    int total_{};
};
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    auto counter = ladder::make_counter(3);
    check(counter() == 3 && counter() == 4, "mutable capture");
    auto plus_one = [](int v) { return v + 1; };
    auto times_two = [](int v) { return v * 2; };
    check(ladder::compose(plus_one, times_two)(5) == 11, "compose");
    check(ladder::apply_n(times_two, 1, 4) == 16, "apply n");
    check(ladder::sum_initializer({1, 2, 3}) == 6, "initializer_list");
    const auto point = ladder::make_point();
    check(point.x == 2 && point.y == 3, "designated initializer");
    std::vector<std::function<int(int)>> ops{plus_one, times_two};
    check(ops[0](7) == 8 && ops[1](7) == 14, "std::function vector");
    ladder::Accumulator acc;
    acc.add(4); acc.add(6);
    check(acc.total() == 10, "function object");
    int captured = 9;
    auto by_ref = [&captured] { captured += 1; };
    by_ref();
    check(captured == 10, "reference capture");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("counter starts at 3; compose(+1, *2)(5) = 11");
    return status;
}
