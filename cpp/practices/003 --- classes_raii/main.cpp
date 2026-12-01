#include <cstddef>
#include <cstdio>
#include <memory>
#include <string_view>
#include <utility>

namespace ladder {
class Buffer {
public:
    explicit Buffer(std::size_t size) : data_(size ? new int[size]{} : nullptr), size_(size) {}
    ~Buffer() = default;
    Buffer(const Buffer&) = delete;
    Buffer& operator=(const Buffer&) = delete;
    Buffer(Buffer&& other) noexcept : data_(std::move(other.data_)), size_(std::exchange(other.size_, 0)) {}
    Buffer& operator=(Buffer&& other) noexcept {
        if (this != &other) { data_ = std::move(other.data_); size_ = std::exchange(other.size_, 0); }
        return *this;
    }
    std::size_t size() const noexcept { return size_; }
    int* data() noexcept { return data_.get(); }
    const int* data() const noexcept { return data_.get(); }
    int& operator[](std::size_t i) { return data_[i]; }
    const int& operator[](std::size_t i) const { return data_[i]; }
private:
    std::unique_ptr<int[]> data_;
    std::size_t size_{};
};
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
    ladder::Buffer b(4);
    check_eq(b.size(), std::size_t{4}, "size");
    b[0] = 7; b[3] = 9;
    check_eq(b[0] + b[3], 16, "indexed access");
    ladder::Buffer moved(std::move(b));
    check_eq(moved.size(), std::size_t{4}, "moved-to size");
    check_eq(b.size(), std::size_t{0}, "moved-from size");
    check_eq(moved[3], 9, "moved data");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("Buffer(4) owns four ints and transfers them on move");
    return status;
}
