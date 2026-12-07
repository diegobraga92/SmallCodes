/// @file
/// Text in and out: parse `key=value` lines from any stream (so tests use string streams), and
/// round-trip whole files through `std::filesystem::path`.  Streams are the seam that makes I/O
/// testable without touching the real console.
#pragma once

#include <filesystem>
#include <istream>
#include <ostream>
#include <string>
#include <utility>
#include <vector>

namespace ladder {

/// One parsed `key=value` pair.
using Entry = std::pair<std::string, int>;

/// Parse `key=value` lines.  Blank lines and lines starting with `#` are skipped; a line without
/// `=` or with a non-integer value throws `std::runtime_error`.
[[nodiscard]] std::vector<Entry> parse_entries(std::istream& input);

/// Write entries back as `key=value` lines.
void write_entries(std::ostream& output, const std::vector<Entry>& entries);

/// Write `text` to `path`, throwing if the file cannot be opened.
void save_file(const std::filesystem::path& path, const std::string& text);

/// Read all of `path` into a string, throwing if the file cannot be opened.
[[nodiscard]] std::string load_file(const std::filesystem::path& path);

}  // namespace ladder
