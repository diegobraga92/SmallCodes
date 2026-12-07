/// @file
/// Walk a directory tree with `std::filesystem`: count by extension, sum sizes, and list relative
/// paths — all from the standard library, no platform `#ifdef`s.
#pragma once

#include <cstddef>
#include <cstdint>
#include <filesystem>
#include <string>
#include <string_view>
#include <vector>

namespace ladder {

/// Recursively count regular files whose extension equals `extension` (e.g. ".txt").
[[nodiscard]] std::size_t count_files_with_extension(const std::filesystem::path& root,
                                                     std::string_view extension);

/// Total byte size of every regular file under `root`.
[[nodiscard]] std::uintmax_t total_size(const std::filesystem::path& root);

/// Relative, sorted POSIX-style paths of every regular file under `root`.
[[nodiscard]] std::vector<std::string> list_relative(const std::filesystem::path& root);

}  // namespace ladder
