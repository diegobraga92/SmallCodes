/// @file
#include "inheritance_polymorphism.hpp"

#include <numbers>

namespace ladder {

Circle::Circle(double radius) : radius_(radius) {}

double Circle::area() const { return std::numbers::pi * radius_ * radius_; }

std::string_view Circle::name() const { return "circle"; }

Rectangle::Rectangle(double width, double height) : width_(width), height_(height) {}

double Rectangle::area() const { return width_ * height_; }

std::string_view Rectangle::name() const { return "rectangle"; }

double total_area(const std::vector<std::unique_ptr<Shape>>& shapes) {
    double total = 0.0;
    // why a reference to unique_ptr: we only read the pointee, never take ownership.
    for (const auto& shape : shapes) {
        total += shape->area();  // one virtual call site, many behaviours
    }
    return total;
}

}  // namespace ladder
