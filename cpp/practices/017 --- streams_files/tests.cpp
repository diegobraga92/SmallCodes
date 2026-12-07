/// @file
#include <filesystem>
#include <sstream>
#include <stdexcept>

#include <gtest/gtest.h>

#include "streams_files.hpp"

namespace {

using ladder::Entry;

TEST(ParseEntries, SkipsBlanksAndComments) {
    std::istringstream input("a=1\n\n# a comment\nb=2\n");
    const std::vector<Entry> entries = ladder::parse_entries(input);
    ASSERT_EQ(entries.size(), 2U);
    EXPECT_EQ(entries.at(0), (Entry{"a", 1}));
    EXPECT_EQ(entries.at(1), (Entry{"b", 2}));
}

TEST(ParseEntries, RejectsMalformedLines) {
    std::istringstream no_separator("just text\n");
    EXPECT_THROW((void)ladder::parse_entries(no_separator), std::runtime_error);

    std::istringstream bad_value("a=3x\n");
    EXPECT_THROW((void)ladder::parse_entries(bad_value), std::runtime_error);
}

TEST(WriteEntries, RoundTripsThroughStringStream) {
    const std::vector<Entry> entries{{"x", 10}, {"y", -4}};
    std::ostringstream output;
    ladder::write_entries(output, entries);

    std::istringstream reread(output.str());
    EXPECT_EQ(ladder::parse_entries(reread), entries);
}

TEST(Files, SaveThenLoadRoundTrips) {
    const std::filesystem::path path =
        std::filesystem::temp_directory_path() / "ladder_streams_roundtrip.txt";
    const std::string text = "alpha=1\nbeta=2\n";

    ladder::save_file(path, text);
    EXPECT_EQ(ladder::load_file(path), text);

    std::filesystem::remove(path);
}

TEST(Files, LoadingAMissingFileThrows) {
    const std::filesystem::path missing =
        std::filesystem::temp_directory_path() / "ladder_definitely_missing.txt";
    EXPECT_THROW((void)ladder::load_file(missing), std::runtime_error);
}

}  // namespace
