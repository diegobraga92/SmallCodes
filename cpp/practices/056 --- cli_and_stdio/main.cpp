#include <cstdio>
#include <expected>
#include <sstream>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {
struct Options {
    std::string input;
    int count{1};
    bool verbose{};
};
std::expected<Options, std::string> parse_args(const std::vector<std::string>& args) {
    Options out;
    for (std::size_t i = 0; i < args.size(); ++i) {
        const std::string& arg = args[i];
        if (arg == "-v" || arg == "--verbose") out.verbose = true;
        else if (arg == "-i" || arg == "--input") {
            if (++i == args.size()) return std::unexpected("missing value for --input");
            out.input = args[i];
        } else if (arg.rfind("--input=", 0) == 0) out.input = arg.substr(8);
        else if (arg == "-n" || arg == "--count") {
            if (++i == args.size()) return std::unexpected("missing value for --count");
            try { out.count = std::stoi(args[i]); } catch (...) { return std::unexpected("bad count"); }
        } else if (arg.rfind("--count=", 0) == 0) {
            try { out.count = std::stoi(arg.substr(8)); } catch (...) { return std::unexpected("bad count"); }
        } else {
            return std::unexpected("unknown argument: " + arg);
        }
        if (out.count < 1 || out.count > 100) return std::unexpected("count out of range");
    }
    if (out.input.empty()) return std::unexpected("input is required");
    return out;
}
void run(std::istream& in, std::ostream& out, const Options& options) {
    std::string line;
    while (std::getline(in, line)) {
        for (int i = 0; i < options.count; ++i) {
            if (options.verbose) out << options.input << ": ";
            out << line << '\n';
        }
    }
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    auto opts = ladder::parse_args({"--input=notes", "-n", "2", "-v"});
    check(opts.has_value(), "parse");
    std::istringstream in("a\n");
    std::ostringstream out;
    ladder::run(in, out, *opts);
    check(out.str() == "notes: a\nnotes: a\n", "run");
    check(!ladder::parse_args({"-n", "2"}), "input required");
    check(!ladder::parse_args({"--input=x", "-n", "0"}), "range");
    check(!ladder::parse_args({"--wat"}), "unknown option");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("--input=notes -n 2 -v repeats one line twice with a prefix");
    return status;
}
