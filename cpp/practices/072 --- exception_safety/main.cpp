#include <cstdio>
#include <stdexcept>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {
struct Throwing {
    static inline int copies_left = 100;
    int value{};
    Throwing() = default;
    explicit Throwing(int v) : value(v) {}
    Throwing(const Throwing& other) : value(other.value) {
        if (copies_left-- <= 0) throw std::runtime_error("copy failed");
    }
    Throwing& operator=(const Throwing& other) {
        if (copies_left-- <= 0) throw std::runtime_error("copy failed");
        value = other.value;
        return *this;
    }
};
class StrongBuffer {
public:
    StrongBuffer() = default;
    StrongBuffer(std::initializer_list<Throwing> items) : data_(items) {}
    StrongBuffer(const StrongBuffer&) = default;
    StrongBuffer& operator=(StrongBuffer other) noexcept {
        data_.swap(other.data_);
        return *this;
    }
    std::size_t size() const noexcept { return data_.size(); }
    const Throwing& operator[](std::size_t i) const { return data_[i]; }
private:
    std::vector<Throwing> data_;
};
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    ladder::StrongBuffer original{ladder::Throwing{1}, ladder::Throwing{2}};
    ladder::StrongBuffer target{ladder::Throwing{9}};
    ladder::Throwing::copies_left = 0;
    bool threw = false;
    try { target = original; } catch (const std::runtime_error&) { threw = true; }
    check(threw, "copy throws");
    check(target.size() == 1 && target[0].value == 9, "target unchanged");
    ladder::Throwing::copies_left = 100;
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("copy-and-swap keeps the target unchanged when the copy throws");
    return status;
}
