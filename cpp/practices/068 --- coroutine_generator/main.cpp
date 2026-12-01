#include <coroutine>
#include <cstdio>
#include <exception>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {
template <class T>
class Generator {
public:
    struct promise_type {
        T current{};
        Generator get_return_object() { return Generator{Handle::from_promise(*this)}; }
        std::suspend_always initial_suspend() noexcept { return {}; }
        std::suspend_always final_suspend() noexcept { return {}; }
        std::suspend_always yield_value(T value) {
            current = std::move(value);
            return {};
        }
        void return_void() noexcept {}
        void unhandled_exception() { std::terminate(); }
    };
    using Handle = std::coroutine_handle<promise_type>;
    explicit Generator(Handle handle) : handle_(handle) {}
    Generator(Generator&& other) noexcept : handle_(std::exchange(other.handle_, {})) {}
    Generator& operator=(Generator&& other) noexcept {
        if (this != &other) {
            if (handle_) handle_.destroy();
            handle_ = std::exchange(other.handle_, {});
        }
        return *this;
    }
    Generator(const Generator&) = delete;
    Generator& operator=(const Generator&) = delete;
    ~Generator() { if (handle_) handle_.destroy(); }
    bool next() {
        if (!handle_ || handle_.done()) return false;
        handle_.resume();
        return !handle_.done();
    }
    T value() const { return handle_.promise().current; }
private:
    Handle handle_{};
};

Generator<int> range(int count) {
    for (int i = 0; i < count; ++i) co_yield i * 10;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    std::vector<int> values;
    auto generator = ladder::range(4);
    while (generator.next()) values.push_back(generator.value());
    check(values == std::vector<int>({0, 10, 20, 30}), "co_yield sequence");
    auto empty = ladder::range(0);
    check(!empty.next(), "empty generator");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("co_yield produced 0, 10, 20, 30");
    return status;
}
