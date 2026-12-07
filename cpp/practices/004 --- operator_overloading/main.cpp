/// @file
#include <iostream>

#include "operator_overloading.hpp"

int main() {
    using ladder::Vec2;
    const Vec2 a{1.0, 2.0};
    const Vec2 b{3.0, 4.0};
    std::cout << "a + b = " << (a + b) << "\n";
    std::cout << "2.0 * a = " << (2.0 * a) << "\n";
    std::cout << "dot(a, b) = " << ladder::dot(a, b) << "\n";
    return 0;
}
