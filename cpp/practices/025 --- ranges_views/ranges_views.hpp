/// @file
/// Lazy pipelines: `std::views` compose filters and transforms without allocating intermediate
/// vectors, and nothing runs until the view is consumed.
#pragma once

#include <cstddef>
#include <vector>

namespace ladder {

/// Even values, squared, stopping at the first square `>= limit`.
[[nodiscard]] std::vector<int> evens_squared_under(const std::vector<int>& values, int limit);

/// Sum of the positive values (a filtered loop, no temporary).
[[nodiscard]] int sum_positive(const std::vector<int>& values);

/// The first `n` values as a new vector.
[[nodiscard]] std::vector<int> first_n(const std::vector<int>& values, std::size_t n);

}  // namespace ladder
