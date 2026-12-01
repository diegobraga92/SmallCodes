#include <cstdio>
#include <optional>
#include <string_view>
#include <type_traits>

#if defined(__unix__) || defined(__APPLE__)
#include <dlfcn.h>
#endif

namespace ladder {
struct CRecord {
    int id;
    double value;
};
static_assert(std::is_standard_layout_v<CRecord>);
static_assert(std::is_trivially_copyable_v<CRecord>);

#if defined(__unix__) || defined(__APPLE__)
using StrlenFn = std::size_t (*)(const char*);
std::optional<StrlenFn> load_strlen() {
    void* handle = dlopen(nullptr, RTLD_NOW);
    if (!handle) return std::nullopt;
    void* symbol = dlsym(handle, "strlen");
    if (!symbol) { dlclose(handle); return std::nullopt; }
    return reinterpret_cast<StrlenFn>(symbol);
}
#else
using StrlenFn = std::size_t (*)(const char*);
std::optional<StrlenFn> load_strlen() { return std::nullopt; }
#endif
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    auto fn = ladder::load_strlen();
#if defined(__unix__) || defined(__APPLE__)
    check(fn.has_value(), "load strlen");
    if (fn) check((*fn)("abcd") == 4, "call loaded symbol");
#else
    check(!fn.has_value(), "non-unix has no dlopen path");
#endif
    ladder::CRecord record{1, 2.5};
    check(record.id == 1 && record.value == 2.5, "C record layout");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("loaded strlen from the current process and called it");
    return status;
}
