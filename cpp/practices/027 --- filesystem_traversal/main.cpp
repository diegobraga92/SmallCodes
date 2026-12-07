/// @file
#include <cstdio>
#include <filesystem>
#include <fstream>

#include "filesystem_traversal.hpp"

namespace fs = std::filesystem;

int main() {
    const fs::path root = fs::temp_directory_path() / "ladder_fs_demo";
    fs::remove_all(root);
    fs::create_directories(root / "sub");
    std::ofstream(root / "a.txt") << "hello";
    std::ofstream(root / "sub" / "b.txt") << "world";
    std::ofstream(root / "sub" / "c.log") << "log";

    std::printf(".txt files: %zu\n", ladder::count_files_with_extension(root, ".txt"));
    std::printf("total bytes: %ju\n", ladder::total_size(root));
    for (const auto& path : ladder::list_relative(root)) {
        std::printf("  %s\n", path.c_str());
    }

    fs::remove_all(root);
    return 0;
}
