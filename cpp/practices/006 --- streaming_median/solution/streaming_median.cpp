/// @file
#include "streaming_median.hpp"

namespace ladder {

void StreamingMedian::add(int value) {
    if (lower_.empty() || value <= lower_.top()) {
        lower_.push(value);
    } else {
        upper_.push(value);
    }
    rebalance();
}

void StreamingMedian::rebalance() {
    // Lower may hold at most one more element than upper.
    if (lower_.size() > upper_.size() + 1) {
        upper_.push(lower_.top());
        lower_.pop();
    } else if (upper_.size() > lower_.size()) {
        lower_.push(upper_.top());
        upper_.pop();
    }
}

double StreamingMedian::median() const {
    if (lower_.size() == upper_.size()) {
        return (static_cast<double>(lower_.top()) + static_cast<double>(upper_.top())) / 2.0;
    }
    return static_cast<double>(lower_.top());  // odd count: lower half is the larger heap
}

}  // namespace ladder
