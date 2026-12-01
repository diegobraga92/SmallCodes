#include <cstdio>
#include <format>
#include <source_location>
#include <string>
#include <string_view>

namespace ladder {
std::string diagnostic(std::string_view message,
                       const std::source_location& where = std::source_location::current()) {
    return std::format("{}:{}: {}", where.file_name(), where.line(), message);
}
std::string format_pair(int number, double value) {
    return std::format("[{:>4}] {:.2f}", number, value);
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    const auto message = ladder::diagnostic("boom");
    check(message.find("main.cpp") != std::string::npos, "file name");
    check(message.find("boom") != std::string::npos, "message");
    check(ladder::format_pair(7, 1.5) == "[   7] 1.50", "format");
    check(std::format("{}", 42) == "42", "direct format");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("diagnostics carry file:line; format pads and rounds");
    return status;
}
