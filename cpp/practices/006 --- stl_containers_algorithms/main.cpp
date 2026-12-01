#include <algorithm>
#include <cstdio>
#include <iterator>
#include <map>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
std::vector<int> evens_sorted(const std::vector<int>& input) {
    std::vector<int> out;
    std::copy_if(input.begin(), input.end(), std::back_inserter(out), [](int v) { return v % 2 == 0; });
    std::sort(out.begin(), out.end());
    return out;
}
std::map<char, int> frequency(std::string_view text) {
    std::map<char, int> out;
    for (char c : text) ++out[c];
    return out;
}
std::vector<std::string> top_n(std::vector<std::string> words, std::size_t n) {
    std::sort(words.begin(), words.end());
    if (words.size() > n) words.resize(n);
    return words;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::evens_sorted({5, 2, 8, 1, 4}) == std::vector<int>({2, 4, 8}), "filter and sort");
    check(ladder::frequency("aab").at('a') == 2, "frequency");
    check(ladder::top_n({"pear", "apple", "fig"}, 2) == std::vector<std::string>({"apple", "fig"}), "top n");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("evens of 5,2,8,1,4 -> 2,4,8");
    return status;
}
