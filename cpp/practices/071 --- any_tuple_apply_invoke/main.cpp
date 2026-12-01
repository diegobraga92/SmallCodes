#include <any>
#include <cstdio>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <tuple>
#include <type_traits>
#include <utility>
#include <variant>

namespace ladder {
std::string describe(const std::any& value) {
    if (!value.has_value()) return "empty";
    if (value.type() == typeid(int)) return "int:" + std::to_string(std::any_cast<int>(value));
    if (value.type() == typeid(std::string)) return "text:" + std::any_cast<std::string>(value);
    return "unknown";
}
std::string describe_variant(const std::variant<int, std::string>& value) {
    return std::visit([](const auto& item) {
        using T = std::decay_t<decltype(item)>;
        if constexpr (std::is_same_v<T, int>) return "int:" + std::to_string(item);
        else return "text:" + item;
    }, value);
}
template <class F, class Tuple>
auto apply_all(F&& f, Tuple&& tuple) {
    return std::apply(std::forward<F>(f), std::forward<Tuple>(tuple));
}
struct Counter {
    int value{};
    int add(int delta) { value += delta; return value; }
};
int invoke_add(Counter& counter, int delta) {
    return std::invoke(&Counter::add, counter, delta);
}
int add(int left, int right) { return left + right; }
int bind_add(int value) {
    auto bound = std::bind(add, std::placeholders::_1, 5);
    return bound(value);
}
int mem_add(Counter& counter, int delta) {
    auto member = std::mem_fn(&Counter::add);
    return member(counter, delta);
}
int ref_inc(std::reference_wrapper<int> value) {
    value.get() += 1;
    return value.get();
}
int move_only(std::move_only_function<int(int)> f, int value) {
    return f(value);
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::describe(std::any{42}) == "int:42", "any int");
    check(ladder::describe(std::any{std::string("x")}) == "text:x", "any string");
    check(ladder::describe(std::any{}) == "empty", "empty any");
    check(ladder::describe_variant(3) == "int:3", "variant int");
    check(ladder::describe_variant(std::string("y")) == "text:y", "variant string");
    check(ladder::apply_all([](int a, int b) { return a + b; }, std::tuple{4, 5}) == 9, "apply");
    ladder::Counter counter;
    check(ladder::invoke_add(counter, 6) == 6, "invoke member");
    check(ladder::bind_add(4) == 9, "bind");
    check(ladder::mem_add(counter, 2) == 8, "mem_fn");
    int value = 3;
    check(ladder::ref_inc(value) == 4 && value == 4, "reference_wrapper");
    auto capture = std::make_unique<int>(7);
    check(ladder::move_only([p = std::move(capture)](int x) { return *p + x; }, 3) == 10, "move_only_function");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("any(42) -> int:42; apply(+, (4,5)) = 9");
    return status;
}
