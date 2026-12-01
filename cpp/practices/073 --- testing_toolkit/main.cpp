#include <cstddef>
#include <cstdio>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
class Suite {
public:
    void expect(bool condition, std::string_view label) {
        ++checks_;
        if (!condition) failures_.push_back(std::string(label));
    }
    template <class A, class B>
    void equal(const A& actual, const B& expected, std::string_view label) {
        ++checks_;
        if (!(actual == expected)) failures_.push_back(std::string(label));
    }
    int checks() const { return checks_; }
    const std::vector<std::string>& failures() const { return failures_; }
    int status() const { return failures_.empty() ? 0 : 1; }
private:
    int checks_{};
    std::vector<std::string> failures_;
};

struct Stats {
    int count{};
    long long sum{};
    int min{};
    int max{};
    void add(int value) {
        if (count == 0) { min = max = value; }
        else { if (value < min) min = value; if (value > max) max = value; }
        ++count;
        sum += value;
    }
    double mean() const { return count == 0 ? 0.0 : static_cast<double>(sum) / count; }
};
}  // namespace ladder

namespace {
ladder::Suite suite;

void test_table() {
    struct Row { int a; int b; int c; int min; int max; };
    const Row rows[] = {{1, 1, 1, 1, 1}, {1, 5, 1, 1, 5}, {-2, 1, 5, -2, 5}};
    for (const auto& row : rows) {
        ladder::Stats stats;
        stats.add(row.a);
        stats.add(row.b);
        stats.add(row.c);
        suite.equal(stats.min, row.min, "table min");
        suite.equal(stats.max, row.max, "table max");
    }
}
void test_property() {
    for (int start = -5; start <= 5; ++start) {
        ladder::Stats stats;
        for (int delta = 0; delta < 4; ++delta) stats.add(start + delta);
        suite.expect(stats.min <= stats.max, "min <= max");
        suite.expect(stats.count == 4, "count");
        suite.expect(stats.sum == 4LL * start + 6, "sum");
    }
}
void test_failure_shape() {
    ladder::Suite local;
    local.equal(1, 2, "intentional mismatch");
    suite.equal(local.status(), 1, "failure is reported");
    suite.equal(local.failures().size(), std::size_t{1}, "one failure");
}
int run() {
    test_table();
    test_property();
    test_failure_shape();
    if (suite.status() != 0) {
        for (const auto& failure : suite.failures()) std::fprintf(stderr, "FAIL: %s\n", failure.c_str());
    }
    return suite.status();
}
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) {
        std::printf("%s: %d failure(s), %d check(s)\n", status ? "FAILED" : "ok",
                    static_cast<int>(suite.failures().size()), suite.checks());
        return status;
    }
    std::puts("table, property and failure-shape checks ran");
    return status;
}
