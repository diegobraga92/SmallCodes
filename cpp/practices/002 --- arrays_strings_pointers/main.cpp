#include <cstddef>
#include <cstdio>
#include <cstring>
#include <string>
#include <string_view>

namespace ladder {
std::size_t cstrlen(const char* s) { return s ? std::strlen(s) : 0; }
std::size_t count_char(const char* s, char needle) {
    std::size_t n = 0;
    if (!s) return 0;
    for (const char* p = s; *p; ++p) if (*p == needle) ++n;
    return n;
}
void reverse_cstr(char* s) {
    if (!s) return;
    std::size_t n = std::strlen(s);
    for (std::size_t i = 0; i < n / 2; ++i) {
        char tmp = s[i]; s[i] = s[n - 1 - i]; s[n - 1 - i] = tmp;
    }
}
std::string join(const char* const* items, std::size_t count, char sep) {
    std::string out;
    for (std::size_t i = 0; i < count; ++i) {
        if (i) out.push_back(sep);
        out.append(items[i] ? items[i] : "");
    }
    return out;
}
}  // namespace ladder

namespace {
int failures = 0;
[[maybe_unused]] void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
template <class A, class B> void check_eq(const A& a, const B& b, std::string_view what) {
    if (!(a == b)) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check_eq(ladder::cstrlen("hello"), std::size_t{5}, "strlen");
    check_eq(ladder::cstrlen(nullptr), std::size_t{0}, "null string");
    check_eq(ladder::count_char("banana", 'a'), std::size_t{3}, "count");
    char text[] = "abcdef";
    ladder::reverse_cstr(text);
    check_eq(std::string(text), std::string("fedcba"), "reverse");
    const char* rows[] = {"x", "y", "z"};
    check_eq(ladder::join(rows, 3, '-'), std::string("x-y-z"), "join");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("banana has 3 a's; abcdef reversed is fedcba");
    return status;
}
