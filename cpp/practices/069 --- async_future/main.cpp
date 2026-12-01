#include <cstdio>
#include <future>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
int sum_async(const std::vector<int>& values) {
    return std::async(std::launch::async, [values] {
        int total = 0;
        for (int value : values) total += value;
        return total;
    }).get();
}
std::future<int> promised(int value) {
    std::promise<int> promise;
    auto future = promise.get_future();
    promise.set_value(value);
    return future;
}
int fail_later() {
    auto future = std::async(std::launch::async, []() -> int {
        throw std::runtime_error("worker failed");
    });
    try { return future.get(); } catch (const std::runtime_error&) { return -1; }
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::sum_async({1, 2, 3, 4}) == 10, "async sum");
    check(ladder::promised(7).get() == 7, "promise");
    check(ladder::fail_later() == -1, "exception through future");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("async sum is 10; a thrown worker exception reaches get()");
    return status;
}
