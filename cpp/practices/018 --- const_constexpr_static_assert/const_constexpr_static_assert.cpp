/// @file
#include "const_constexpr_static_assert.hpp"

namespace ladder {

std::vector<int> primes_up_to(int limit) {
    std::vector<int> primes;
    for (int candidate = 2; candidate <= limit; ++candidate) {
        if (is_prime(candidate)) {  // the same constexpr function, called at runtime here
            primes.push_back(candidate);
        }
    }
    return primes;
}

}  // namespace ladder
