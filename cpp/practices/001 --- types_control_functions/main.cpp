#include <charconv>
#include <cstdio>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
std::optional<int> parse_int(std::string_view text) {
    if (text.empty()) return std::nullopt;
    int value{};
    const auto [end, ec] = std::from_chars(text.data(), text.data() + text.size(), value);
    if (ec != std::errc{} || end != text.data() + text.size()) return std::nullopt;
    return value;
}
int clamp_int(int value, int lo, int hi) {
    return value < lo ? lo : (value > hi ? hi : value);
}
std::string sign_label(int value) {
    if (value < 0) return "negative";
    if (value == 0) return "zero";
    return "positive";
}
std::string join(const std::vector<std::string>& parts, std::string_view sep) {
    std::string out;
    for (std::size_t i = 0; i < parts.size(); ++i) {
        if (i != 0) out.append(sep);
        out.append(parts[i]);
    }
    return out;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
template <class A, class B> void check_eq(const A& a, const B& b, std::string_view what) {
    if (!(a == b)) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void test_parse() {
    check_eq(ladder::parse_int("42").value_or(-1), 42, "parse decimal");
    check_eq(ladder::parse_int("-7").value_or(0), -7, "parse negative");
    check(!ladder::parse_int(" 7"), "leading space rejected");
    check(!ladder::parse_int("7x"), "trailing junk rejected");
    check(!ladder::parse_int("999999999999999999999"), "overflow rejected");
}
void test_control_and_join() {
    check_eq(ladder::clamp_int(5, 1, 3), 3, "clamp high");
    check_eq(ladder::sign_label(0), std::string("zero"), "zero label");
    check_eq(ladder::join({"a", "b", "c"}, ","), std::string("a,b,c"), "join");
    check_eq(ladder::join({}, ","), std::string(""), "empty join");
}
int run() { test_parse(); test_control_and_join(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("42 -> 42; 5 clamped to [1,3] -> 3; a,b,c joined");
    return status;
}
