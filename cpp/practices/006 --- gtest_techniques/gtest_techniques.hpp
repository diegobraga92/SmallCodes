/// @file
/// The subject of this item is *GoogleTest*, not the trivial statistics below.  The functions
/// exist only so the test file can demonstrate the techniques a real suite needs: plain `TEST`,
/// fixtures (`TEST_F`), parameterised cases (`TEST_P`), exception assertions and `SCOPED_TRACE`.
#pragma once

#include <vector>

namespace ladder {

/// Sum of `values` (0 for an empty vector).
[[nodiscard]] int sum(const std::vector<int>& values) noexcept;

/// Arithmetic mean.  Throws `std::invalid_argument` on an empty vector: the mean is undefined,
/// so returning `0` would be a lie.
[[nodiscard]] double mean(const std::vector<int>& values);

/// Whether `value` is divisible by two.
[[nodiscard]] bool is_even(int value) noexcept;

}  // namespace ladder
