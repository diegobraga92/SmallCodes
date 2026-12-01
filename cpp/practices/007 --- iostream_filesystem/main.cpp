#include <algorithm>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
std::vector<std::string> read_lines(std::istream& in) {
    std::vector<std::string> out;
    std::string line;
    while (std::getline(in, line)) out.push_back(line);
    return out;
}
void write_lines(std::ostream& out, const std::vector<std::string>& lines) {
    for (const auto& line : lines) out << line << '\n';
}
std::vector<std::string> regular_files(const std::filesystem::path& dir) {
    std::vector<std::string> out;
    for (const auto& entry : std::filesystem::directory_iterator(dir)) {
        if (entry.is_regular_file()) out.push_back(entry.path().filename().string());
    }
    std::sort(out.begin(), out.end());
    return out;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    std::istringstream in("alpha\nbeta\n");
    check(ladder::read_lines(in) == std::vector<std::string>({"alpha", "beta"}), "read lines");
    std::ostringstream out;
    ladder::write_lines(out, {"x", "y"});
    check(out.str() == "x\ny\n", "write lines");
    const auto dir = std::filesystem::temp_directory_path() / "smallcodes_cpp_007";
    std::filesystem::remove_all(dir);
    std::filesystem::create_directories(dir);
    std::ofstream(dir / "b.txt") << "b";
    std::ofstream(dir / "a.txt") << "a";
    check(ladder::regular_files(dir) == std::vector<std::string>({"a.txt", "b.txt"}), "filesystem listing");
    std::filesystem::remove_all(dir);
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("read two lines, wrote two lines, listed a temporary directory");
    return status;
}
