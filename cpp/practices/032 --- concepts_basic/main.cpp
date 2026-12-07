/// @file
#include <cstdio>
#include <string>

#include "concepts_basic.hpp"

int main() {
    std::printf("square(4) = %d\n", ladder::square(4));
    std::printf("square_int(5) = %d\n", ladder::square_int(5));
    std::printf("add_together(\"a\",\"b\") = %s\n",
                ladder::add_together(std::string("a"), std::string("b")).c_str());
    std::printf("numeric_kind<std::string>() = %s\n",
                ladder::numeric_kind<std::string>());
    return 0;
}
