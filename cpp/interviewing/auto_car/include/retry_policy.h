#pragma once

#include <chrono>
#include <optional>

namespace vehicle {

// A policy object calculates whether another attempt is allowed and,
// if so, how long the caller should wait before trying again.
//
// It does not perform network requests or sleep. Keeping policy separate
// makes it easy to test and avoids hiding blocking behavior inside a helper.
class RetryPolicy {
public:
    using Milliseconds = std::chrono::milliseconds;

    RetryPolicy(unsigned max_attempts,
                Milliseconds initial_delay,
                Milliseconds maximum_delay)
        : max_attempts_(max_attempts),
          initial_delay_(initial_delay),
          maximum_delay_(maximum_delay) {}

    // attempt is zero-based: 0 means "the first retry after the initial failure".
    // nullopt means the retry budget has been exhausted.
    std::optional<Milliseconds> delay_for(unsigned attempt) const {
        if (attempt >= max_attempts_) {
            return std::nullopt;
        }

        // Exponential backoff: 100ms, 200ms, 400ms, 800ms...
        // Stop increasing once we reach maximum_delay_.
        auto delay = initial_delay_;

        for (unsigned i = 0; i < attempt; ++i) {
            if (delay >= maximum_delay_ / 2) {
                delay = maximum_delay_;
                break;
            }
            delay *= 2;
        }

        if (delay > maximum_delay_) {
            delay = maximum_delay_;
        }

        return delay;
    }

private:
    unsigned max_attempts_;
    Milliseconds initial_delay_;
    Milliseconds maximum_delay_;
};

} // namespace vehicle
