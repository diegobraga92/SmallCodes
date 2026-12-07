/// @file
#include "chrono_time.hpp"

#include <charconv>
#include <cstdio>
#include <stdexcept>
#include <system_error>

namespace ladder {
namespace {

int to_int(std::string_view part) {
    int value = 0;
    const auto [end, error] = std::from_chars(part.data(), part.data() + part.size(), value);
    if (error != std::errc{} || end != part.data() + part.size() || value < 0) {
        throw std::invalid_argument("expected a non-negative integer");
    }
    return value;
}

}  // namespace

std::chrono::seconds parse_duration(std::string_view text) {
    const auto colon = text.find(':');
    if (colon == std::string_view::npos) {
        throw std::invalid_argument("expected MM:SS, no ':' found");
    }
    const int minutes = to_int(text.substr(0, colon));
    const int seconds = to_int(text.substr(colon + 1));
    if (seconds >= 60) {
        throw std::invalid_argument("seconds must be less than 60");
    }
    return std::chrono::seconds{minutes * 60 + seconds};
}

std::string format_duration(std::chrono::seconds duration) {
    const auto total = duration.count();
    const auto minutes = total / 60;
    const auto seconds = total % 60;
    char buffer[64];
    std::snprintf(buffer, sizeof(buffer), "%02lld:%02lld", static_cast<long long>(minutes),
                  static_cast<long long>(seconds));
    return buffer;
}

Stopwatch::Stopwatch() : start_(std::chrono::steady_clock::now()) {}

std::chrono::milliseconds Stopwatch::elapsed() const {
    return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() -
                                                                 start_);
}

void Stopwatch::reset() { start_ = std::chrono::steady_clock::now(); }

}  // namespace ladder
