/// @file
/// Token-bucket rate limiter with an explicit timestamp: refill by elapsed time,
/// cap at capacity, and allow fractional requests.
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <cmath>

namespace ladder {

class TokenBucket {
public:
    TokenBucket(double capacity, double refill_per_sec, std::int64_t now_ms)
        : capacity_(capacity),
          tokens_(capacity),
          refill_per_sec_(refill_per_sec),
          last_ms_(now_ms) {}

    bool try_acquire(std::int64_t now_ms, double tokens = 1.0) {
        refill(now_ms);
        if (tokens_ >= tokens) {
            tokens_ -= tokens;
            return true;
        }
        return false;
    }

    double available(std::int64_t now_ms) {
        refill(now_ms);
        return tokens_;
    }

private:
    void refill(std::int64_t now_ms) {
        const std::int64_t elapsed = now_ms > last_ms_ ? now_ms - last_ms_ : 0;
        const double added = static_cast<double>(elapsed) / 1000.0 * refill_per_sec_;
        tokens_ = std::min(capacity_, tokens_ + added);
        last_ms_ = std::max(last_ms_, now_ms);
    }

    double capacity_;
    double tokens_;
    double refill_per_sec_;
    std::int64_t last_ms_;
};

}  // namespace ladder

int main() {
    ladder::TokenBucket bucket(2.0, 1.0, 0);
    assert(bucket.try_acquire(0, 1.0));
    assert(bucket.try_acquire(0, 1.0));
    assert(!bucket.try_acquire(0, 1.0));  // bucket empty

    assert(bucket.try_acquire(1000, 1.0));  // one token refilled after a second
    assert(!bucket.try_acquire(1000, 1.0));
    assert(!bucket.try_acquire(1000, 5.0));  // cannot borrow future tokens

    // Refill is capped at capacity even after a long idle period.
    assert(std::abs(bucket.available(1'000'000) - 2.0) < 1e-9);

    // Fractional tokens work for cost-based limits.
    ladder::TokenBucket fractional(1.0, 2.0, 0);
    assert(fractional.try_acquire(0, 0.5));
    assert(fractional.try_acquire(0, 0.5));
    assert(!fractional.try_acquire(0, 0.5));
    assert(fractional.try_acquire(250, 0.5));  // 2 tokens/sec * 0.25s = 0.5
    return 0;
}