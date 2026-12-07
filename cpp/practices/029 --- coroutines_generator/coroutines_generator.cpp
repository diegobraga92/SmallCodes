/// @file
#include "coroutines_generator.hpp"

namespace ladder {

Generator<int> iota(int start, int count) {
    for (int i = 0; i < count; ++i) {
        co_yield start + i;  // suspend here, resume on the next ++
    }
}

Generator<int> fibonacci(int count) {
    int a = 0;
    int b = 1;
    for (int i = 0; i < count; ++i) {
        co_yield a;
        const int next = a + b;
        a = b;
        b = next;
    }
}

std::vector<int> collect(Generator<int> generator) {
    std::vector<int> out;
    for (int value : generator) {
        out.push_back(value);
    }
    return out;
}

}  // namespace ladder
