#include <cstdio>
#include <expected>
#include <stdexcept>
#include <string>
#include <string_view>

namespace ladder {
int parse_port_or_throw(std::string_view text) {
    int value = 0;
    try { value = std::stoi(std::string(text)); }
    catch (const std::exception&) { throw std::invalid_argument("port must be an integer"); }
    if (value < 1 || value > 65535) throw std::out_of_range("port out of range");
    return value;
}
std::expected<int, std::string> parse_port(std::string_view text) {
    try { return parse_port_or_throw(text); }
    catch (const std::exception& e) { return std::unexpected(e.what()); }
}
std::expected<int, std::string> twice(std::string_view text) {
    auto value = parse_port(text);
    if (!value) return value;
    if (*value > 32767) return std::unexpected("doubled port out of range");
    return *value * 2;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    bool threw = false;
    try { (void)ladder::parse_port_or_throw("0"); } catch (const std::out_of_range&) { threw = true; }
    check(threw, "exception path");
    check(ladder::parse_port("8080").value() == 8080, "expected value");
    check(!ladder::parse_port("nope"), "expected error");
    check(ladder::twice("80").value() == 160, "pipeline");
    check(!ladder::twice("40000"), "pipeline short-circuit");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("8080 parses; 0 throws; twice(40000) short-circuits");
    return status;
}
