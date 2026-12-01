#include <cstdio>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <utility>

namespace ladder {
template <class... Ts>
auto sum_all(Ts... values) { return (values + ... + 0); }

template <class... Ts>
auto product_all(Ts... values) { return (values * ... * 1); }

template <class F, class Tuple>
auto apply_tuple(F&& f, Tuple&& tuple) {
    return std::apply(std::forward<F>(f), std::forward<Tuple>(tuple));
}

template <class T>
std::string kind() {
    if constexpr (std::is_integral_v<T>) return "integral";
    else if constexpr (std::is_floating_point_v<T>) return "floating";
    else return "other";
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::sum_all(1, 2, 3, 4) == 10, "sum fold");
    check(ladder::sum_all() == 0, "empty sum");
    check(ladder::product_all(2, 3, 4) == 24, "product fold");
    check(ladder::apply_tuple([](int a, int b) { return a * b; }, std::tuple{6, 7}) == 42, "apply");
    check(ladder::kind<int>() == "integral", "integral kind");
    check(ladder::kind<double>() == "floating", "floating kind");
    check(ladder::kind<std::string>() == "other", "other kind");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("sum(1,2,3,4) = 10; apply(*, tuple(6,7)) = 42");
    return status;
}
