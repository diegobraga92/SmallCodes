/// @file
#include <cstdio>
#include <string>

#include "shared_ptr_from_scratch.hpp"

int main() {
    auto first = ladder::make_shared<std::string>("hello");
    ladder::WeakPtr<std::string> weak(first);
    {
        auto second = first;
        std::printf("owners=%ld value=%s\n", first.use_count(), second->c_str());
    }
    std::printf("after scope owners=%ld expired=%d\n", first.use_count(), weak.expired());
    first.reset();
    std::printf("after reset expired=%d\n", weak.expired());
    return 0;
}