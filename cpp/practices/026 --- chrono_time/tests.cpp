/// @file
#include <chrono>
#include <stdexcept>

#include <gtest/gtest.h>

#include "chrono_time.hpp"

namespace {

TEST(Chrono, ParseMmSs) {
    EXPECT_EQ(ladder::parse_duration("02:30").count(), 150);
    EXPECT_EQ(ladder::parse_duration("00:00").count(), 0);
    EXPECT_THROW((void)ladder::parse_duration("90"), std::invalid_argument);    // no colon
    EXPECT_THROW((void)ladder::parse_duration("01:75"), std::invalid_argument);  // seconds >= 60
}

TEST(Chrono, FormatMmSs) {
    EXPECT_EQ(ladder::format_duration(std::chrono::seconds{90}), "01:30");
    EXPECT_EQ(ladder::format_duration(std::chrono::seconds{5}), "00:05");
    EXPECT_EQ(ladder::format_duration(std::chrono::seconds{600}), "10:00");
}

TEST(Chrono, FormatAndParseRoundTrip) {
    for (const char* text : {"00:00", "00:59", "12:34", "99:59"}) {
        EXPECT_EQ(ladder::format_duration(ladder::parse_duration(text)), text);
    }
}

TEST(Chrono, StopwatchElapsedIsNonNegative) {
    ladder::Stopwatch watch;
    EXPECT_GE(watch.elapsed().count(), 0);
    watch.reset();
    EXPECT_GE(watch.elapsed().count(), 0);
}

}  // namespace
