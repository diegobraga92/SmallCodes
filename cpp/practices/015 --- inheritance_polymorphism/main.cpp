/// @file
#include <cstdio>
#include <memory>
#include <vector>

#include "inheritance_polymorphism.hpp"

int main() {
    std::vector<std::unique_ptr<ladder::Shape>> shapes;
    shapes.push_back(std::make_unique<ladder::Circle>(2.0));
    shapes.push_back(std::make_unique<ladder::Rectangle>(3.0, 4.0));

    for (const auto& shape : shapes) {
        std::printf("%.*s area = %.2f\n", static_cast<int>(shape->name().size()),
                    shape->name().data(), shape->area());
    }
    std::printf("total area = %.2f\n", ladder::total_area(shapes));
    return 0;
}
