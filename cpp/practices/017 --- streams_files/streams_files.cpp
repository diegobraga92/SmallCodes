/// @file
#include "streams_files.hpp"

#include <charconv>
#include <fstream>
#include <sstream>
#include <stdexcept>
#include <system_error>

namespace ladder {

std::vector<Entry> parse_entries(std::istream& input) {
    std::vector<Entry> entries;
    std::string line;
    while (std::getline(input, line)) {
        if (line.empty() || line.front() == '#') {
            continue;
        }
        const auto separator = line.find('=');
        if (separator == std::string::npos) {
            throw std::runtime_error("missing '=' in line: " + line);
        }
        std::string key = line.substr(0, separator);
        const std::string value_text = line.substr(separator + 1);

        int value = 0;
        const char* begin = value_text.data();
        const char* end_text = value_text.data() + value_text.size();
        const auto [end, error] = std::from_chars(begin, end_text, value);
        // why check `end == end_text`: from_chars accepts a prefix, so "3x" would parse as 3.
        if (error != std::errc{} || end != end_text) {
            throw std::runtime_error("bad integer in line: " + line);
        }
        entries.emplace_back(std::move(key), value);
    }
    return entries;
}

void write_entries(std::ostream& output, const std::vector<Entry>& entries) {
    for (const auto& [key, value] : entries) {
        output << key << '=' << value << '\n';
    }
}

void save_file(const std::filesystem::path& path, const std::string& text) {
    std::ofstream file(path, std::ios::binary | std::ios::trunc);
    if (!file) {
        throw std::runtime_error("cannot open for writing: " + path.string());
    }
    file << text;
}

std::string load_file(const std::filesystem::path& path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) {
        throw std::runtime_error("cannot open for reading: " + path.string());
    }
    std::ostringstream buffer;
    buffer << file.rdbuf();
    return buffer.str();
}

}  // namespace ladder
