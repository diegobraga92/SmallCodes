/// @file
/// Streams, filesystem, chrono and std::format: the modern standard-library
/// pieces that replace printf, POSIX path juggling and hand-rolled timers.
#include <algorithm>
#include <cassert>
#include <chrono>
#include <filesystem>
#include <format>
#include <fstream>
#include <iostream>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace {

// ============ 1. Streams as the I/O seam ============
// Take an istream/ostream, not a file path: tests can pass std::istringstream
// and the same code works on files, sockets and the console.

std::vector<std::pair<std::string, int>> parse_entries(std::istream& input) {
    std::vector<std::pair<std::string, int>> entries;
    std::string line;
    while (std::getline(input, line)) {
        if (line.empty() || line.front() == '#') {
            continue;
        }
        const auto equals = line.find('=');
        if (equals == std::string::npos) {
            throw std::runtime_error("missing '=' in line: " + line);
        }
        const std::string key = line.substr(0, equals);
        const int value = std::stoi(line.substr(equals + 1));
        entries.emplace_back(key, value);
    }
    return entries;
}

void write_entries(std::ostream& output,
                   const std::vector<std::pair<std::string, int>>& entries) {
    for (const auto& [key, value] : entries) {
        output << key << '=' << value << '\n';
    }
}

std::string load_file(const std::filesystem::path& path) {
    std::ifstream in(path);  // RAII: closes on scope exit
    if (!in) {
        throw std::runtime_error("cannot open " + path.string());
    }
    std::ostringstream buffer;
    buffer << in.rdbuf();  // one read for the whole file
    return buffer.str();
}

void save_file(const std::filesystem::path& path, const std::string& text) {
    std::ofstream out(path);
    if (!out) {
        throw std::runtime_error("cannot write " + path.string());
    }
    out << text;
}

// ============ 2. std::filesystem ============
// recursive_directory_iterator walks a tree; compare/format paths through
// std::filesystem::path, never by concatenating strings.

std::vector<std::string> list_relative(const std::filesystem::path& root) {
    std::vector<std::string> result;
    for (const auto& entry : std::filesystem::recursive_directory_iterator(root)) {
        if (!entry.is_regular_file()) {
            continue;
        }
        // lexically_relative keeps the result portable; generic_string uses '/'.
        result.push_back(entry.path().lexically_relative(root).generic_string());
    }
    std::sort(result.begin(), result.end());
    return result;
}

std::size_t count_files_with_extension(const std::filesystem::path& root,
                                       std::string_view extension) {
    std::size_t count = 0;
    for (const auto& entry : std::filesystem::recursive_directory_iterator(root)) {
        if (entry.is_regular_file() && entry.path().extension() == extension) {
            ++count;
        }
    }
    return count;
}

// ============ 3. std::chrono ============
// Durations carry their unit in the type; steady_clock is monotonic, so elapsed
// time cannot jump backwards when the wall clock is adjusted.

std::chrono::seconds parse_duration(std::string_view text) {
    const auto colon = text.find(':');
    if (colon == std::string_view::npos) {
        throw std::invalid_argument("expected MM:SS");
    }
    const int minutes = std::stoi(std::string(text.substr(0, colon)));
    const int seconds = std::stoi(std::string(text.substr(colon + 1)));
    if (minutes < 0 || seconds < 0 || seconds >= 60) {
        throw std::invalid_argument("seconds must be in [0, 60)");
    }
    return std::chrono::minutes(minutes) + std::chrono::seconds(seconds);
}

std::string format_duration(std::chrono::seconds duration) {
    const auto total = duration.count();
    return std::format("{:02d}:{:02d}", total / 60, total % 60);
}

class Stopwatch {
public:
    Stopwatch() : start_(std::chrono::steady_clock::now()) {}

    [[nodiscard]] std::chrono::milliseconds elapsed() const {
        return std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::steady_clock::now() - start_);
    }

    void reset() { start_ = std::chrono::steady_clock::now(); }

private:
    std::chrono::steady_clock::time_point start_;
};

// ============ 4. std::format (C++20) ============
// Type-checked format strings; the result is a std::string, no buffer sizing.

std::string format_receipt_row(const std::string& name, int quantity, double price) {
    return std::format("{:<12} {:>6} {:>10.2f}", name, quantity, price);
}

std::string format_hex(int value) {
    return std::format("0x{:04x}", value);
}

std::string pad_center(const std::string& text, int width) {
    const int padding = width - static_cast<int>(text.size());
    if (padding <= 0) {
        return text;
    }
    const int left = padding / 2;
    const int right = padding - left;
    return std::string(left, ' ') + text + std::string(right, ' ');
}

}  // namespace

int main() {
    std::istringstream input("# comment\nport=8080\ntimeout=30\n");
    const auto entries = parse_entries(input);
    assert(entries.size() == 2);
    assert(entries[0].first == "port" && entries[0].second == 8080);
    assert(entries[1].first == "timeout" && entries[1].second == 30);

    assert(format_duration(parse_duration("02:05")) == "02:05");
    assert(format_hex(255) == "0x00ff");
    assert(format_receipt_row("apple", 3, 1.5) == "apple             3       1.50");
    assert(pad_center("hi", 6) == "  hi  ");

    const auto dir = std::filesystem::temp_directory_path() / "ladder_refresher_35";
    std::filesystem::create_directories(dir / "nested");
    save_file(dir / "a.txt", "one");
    save_file(dir / "nested" / "b.txt", "two");
    assert(load_file(dir / "a.txt") == "one");

    std::ostringstream out;
    write_entries(out, entries);
    assert(out.str() == "port=8080\ntimeout=30\n");

    const auto files = list_relative(dir);
    assert((files == std::vector<std::string>{"a.txt", "nested/b.txt"}));
    assert(count_files_with_extension(dir, ".txt") == 2);

    Stopwatch watch;
    assert(watch.elapsed() >= std::chrono::milliseconds(0));

    std::filesystem::remove_all(dir);
    std::cout << "streams/filesystem/chrono/format refresher ok\n";
    return 0;
}
