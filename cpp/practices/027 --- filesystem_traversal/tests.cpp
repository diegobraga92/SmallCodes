/// @file
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

#include <gtest/gtest.h>

#include "filesystem_traversal.hpp"

namespace {

class FilesystemTraversal : public ::testing::Test {
protected:
    void SetUp() override {
        root_ = std::filesystem::temp_directory_path() / "ladder_fs_traversal_test";
        std::filesystem::remove_all(root_);
        std::filesystem::create_directories(root_ / "sub");
        write(root_ / "a.txt", "hello");              // 5 bytes
        write(root_ / "sub" / "b.txt", "world!");     // 6 bytes
        write(root_ / "sub" / "c.log", "log");        // 3 bytes
    }

    void TearDown() override { std::filesystem::remove_all(root_); }

    static void write(const std::filesystem::path& path, const std::string& text) {
        std::ofstream(path, std::ios::binary) << text;
    }

    std::filesystem::path root_;
};

TEST_F(FilesystemTraversal, CountsByExtensionRecursively) {
    EXPECT_EQ(ladder::count_files_with_extension(root_, ".txt"), 2U);
    EXPECT_EQ(ladder::count_files_with_extension(root_, ".log"), 1U);
    EXPECT_EQ(ladder::count_files_with_extension(root_, ".md"), 0U);
}

TEST_F(FilesystemTraversal, TotalSizeSumsRegularFiles) {
    EXPECT_EQ(ladder::total_size(root_), std::uintmax_t{14});
}

TEST_F(FilesystemTraversal, ListRelativeIsSortedAndRecursive) {
    const auto files = ladder::list_relative(root_);
    EXPECT_EQ(files, (std::vector<std::string>{"a.txt", "sub/b.txt", "sub/c.log"}));
}

TEST_F(FilesystemTraversal, MissingRootIsEmpty) {
    const auto missing = root_ / "does-not-exist";
    EXPECT_EQ(ladder::count_files_with_extension(missing, ".txt"), 0U);
    EXPECT_TRUE(ladder::list_relative(missing).empty());
}

}  // namespace
