/// @file
#include "filesystem_traversal.hpp"

#include <algorithm>

namespace ladder {
namespace fs = std::filesystem;

std::size_t count_files_with_extension(const fs::path& root, std::string_view extension) {
    std::size_t count = 0;
    if (!fs::exists(root)) {
        return 0;
    }
    for (const auto& entry : fs::recursive_directory_iterator(root)) {
        if (entry.is_regular_file() && entry.path().extension().string() == extension) {
            ++count;
        }
    }
    return count;
}

std::uintmax_t total_size(const fs::path& root) {
    std::uintmax_t total = 0;
    if (!fs::exists(root)) {
        return 0;
    }
    for (const auto& entry : fs::recursive_directory_iterator(root)) {
        if (entry.is_regular_file()) {
            total += entry.file_size();
        }
    }
    return total;
}

std::vector<std::string> list_relative(const fs::path& root) {
    std::vector<std::string> paths;
    if (!fs::exists(root)) {
        return paths;
    }
    for (const auto& entry : fs::recursive_directory_iterator(root)) {
        if (entry.is_regular_file()) {
            paths.push_back(fs::relative(entry.path(), root).generic_string());
        }
    }
    std::sort(paths.begin(), paths.end());
    return paths;
}

}  // namespace ladder
