/// @file
/// Top-K frequent tokens: count as tokens stream in, then answer on demand, deterministically.
/// Ordering is count descending, then token ascending, so `HashMap` iteration order never leaks.
#pragma once

#include <cstddef>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace ladder {

class TopK {
public:
    explicit TopK(std::size_t k) noexcept;

    /// Register one occurrence of `token`.
    void observe(std::string_view token);

    /// The `k` most frequent tokens as `(token, count)`, ties broken by token ascending.
    /// Returns fewer than `k` pairs when the vocabulary is smaller, and none when `k == 0`.
    [[nodiscard]] std::vector<std::pair<std::string, int>> top() const;

    [[nodiscard]] std::size_t distinct() const noexcept { return counts_.size(); }

private:
    std::size_t k_;
    std::unordered_map<std::string, int> counts_;
};

}  // namespace ladder
