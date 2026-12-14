/// @file
#include <cstdio>

#include "top_k_frequent.hpp"

int main() {
    ladder::TopK topk(2);
    for (const char* token : {"a", "b", "a", "c", "a", "b"}) {
        topk.observe(token);
    }
    for (const auto& [token, count] : topk.top()) {
        std::printf("%-4s %d\n", token.c_str(), count);
    }
    return 0;
}
