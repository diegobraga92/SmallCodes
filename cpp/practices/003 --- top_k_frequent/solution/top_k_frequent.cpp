/// @file
#include "top_k_frequent.hpp"

#include <algorithm>

namespace ladder {

TopK::TopK(std::size_t k) noexcept : k_(k) {}

void TopK::observe(std::string_view token) { ++counts_[std::string(token)]; }

std::vector<std::pair<std::string, int>> TopK::top() const {
    std::vector<std::pair<std::string, int>> ordered(counts_.begin(), counts_.end());
    // why sort by (count desc, token asc): HashMap order is unspecified, so an output that
    // depended on it would differ between runs. The tie-break makes the result reproducible.
    std::sort(ordered.begin(), ordered.end(), [](const auto& a, const auto& b) {
        if (a.second != b.second) {
            return a.second > b.second;
        }
        return a.first < b.first;
    });
    if (ordered.size() > k_) {
        ordered.resize(k_);
    }
    return ordered;
}

}  // namespace ladder
