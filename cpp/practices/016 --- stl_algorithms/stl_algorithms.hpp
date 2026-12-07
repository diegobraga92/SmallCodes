/// @file
/// Composing the standard algorithms instead of hand-written loops: the loop disappears into
/// `copy_if` / `transform` / `accumulate`, so the intent becomes the code.
#pragma once

#include <cstddef>
#include <vector>

namespace ladder {

/// The even values, in order.
[[nodiscard]] std::vector<int> keep_evens(const std::vector<int>& values);

/// Element-wise square.
[[nodiscard]] std::vector<int> squared(const std::vector<int>& values);

/// Arithmetic sum (wider accumulator so large inputs do not overflow an int).
[[nodiscard]] long long sum(const std::vector<int>& values);

/// A copy sorted from largest to smallest (the input is left alone).
[[nodiscard]] std::vector<int> sorted_desc(std::vector<int> values);

/// How many values are strictly greater than `threshold`.
[[nodiscard]] std::size_t count_above(const std::vector<int>& values, int threshold);

}  // namespace ladder
