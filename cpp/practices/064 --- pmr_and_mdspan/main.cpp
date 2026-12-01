#include <cstddef>
#include <cstdio>
#include <memory_resource>
#include <span>
#include <string_view>
#include <vector>

namespace ladder {
class Matrix {
public:
    Matrix(std::size_t rows, std::size_t cols, std::pmr::memory_resource* resource)
        : data_(rows * cols, 0, resource), rows_(rows), cols_(cols) {}
    int& operator()(std::size_t row, std::size_t col) { return data_[row * cols_ + col]; }
    int operator()(std::size_t row, std::size_t col) const { return data_[row * cols_ + col]; }
    std::span<int> row(std::size_t r) { return {data_.data() + r * cols_, cols_}; }
    std::size_t rows() const { return rows_; }
    std::size_t cols() const { return cols_; }
private:
    std::pmr::vector<int> data_;
    std::size_t rows_;
    std::size_t cols_;
};
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    std::pmr::monotonic_buffer_resource pool;
    ladder::Matrix matrix(2, 3, &pool);
    matrix(0, 0) = 1;
    matrix(1, 2) = 9;
    check(matrix(0, 0) == 1 && matrix(1, 2) == 9, "indexing");
    auto first = matrix.row(0);
    check(first.size() == 3, "row span size");
    check(matrix.rows() == 2 && matrix.cols() == 3, "dimensions");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("2x3 matrix allocated from a monotonic pmr resource");
    return status;
}
