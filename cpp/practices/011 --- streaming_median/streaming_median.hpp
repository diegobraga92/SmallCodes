/// @file
/// Streaming median with two heaps: a max-heap for the lower half and a min-heap for the upper
/// half.  Insert is O(log n) and the query is O(1), so re-sorting is never needed.
#pragma once

#include <cstddef>
#include <queue>
#include <vector>

namespace ladder {

class StreamingMedian {
public:
    void add(int value);

    /// Median of everything added so far.  Requires at least one value (checked in tests).
    [[nodiscard]] double median() const;

    [[nodiscard]] std::size_t size() const noexcept { return lower_.size() + upper_.size(); }
    [[nodiscard]] bool empty() const noexcept { return size() == 0; }

private:
    void rebalance();

    std::priority_queue<int> lower_;                              // max-heap: largest of lower half
    std::priority_queue<int, std::vector<int>, std::greater<>> upper_;  // min-heap: smallest of upper
};

}  // namespace ladder
