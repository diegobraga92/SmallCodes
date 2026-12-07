/// @file
/// Time as types: `std::chrono` durations prevent unit mix-ups, `MM:SS` parsing/formatting stays
/// exact, and a `steady_clock` stopwatch measures elapsed time without a wall-clock jump.
#pragma once

#include <chrono>
#include <string>
#include <string_view>

namespace ladder {

/// Parse "MM:SS" into a duration; throws `std::invalid_argument` on malformed input.
[[nodiscard]] std::chrono::seconds parse_duration(std::string_view text);

/// Format a duration as zero-padded "MM:SS".
[[nodiscard]] std::string format_duration(std::chrono::seconds duration);

/// A monotonic stopwatch: `elapsed()` never goes backwards, even across clock adjustments.
class Stopwatch {
public:
    Stopwatch();
    [[nodiscard]] std::chrono::milliseconds elapsed() const;
    void reset();

private:
    std::chrono::steady_clock::time_point start_;
};

}  // namespace ladder
