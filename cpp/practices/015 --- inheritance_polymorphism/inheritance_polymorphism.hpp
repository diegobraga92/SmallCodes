/// @file
/// Polymorphism through a virtual interface: a heterogeneous collection behaves correctly through
/// base-class pointers, and the exercise shows why copying a base by value (slicing) is a bug.
#pragma once

#include <memory>
#include <string_view>
#include <vector>

namespace ladder {

/// Abstract interface: nothing here knows about circles or rectangles.
class Shape {
public:
    virtual ~Shape() = default;
    [[nodiscard]] virtual double area() const = 0;
    [[nodiscard]] virtual std::string_view name() const = 0;
};

class Circle final : public Shape {
public:
    explicit Circle(double radius);
    [[nodiscard]] double area() const override;
    [[nodiscard]] std::string_view name() const override;

private:
    double radius_;
};

class Rectangle : public Shape {
public:
    Rectangle(double width, double height);
    [[nodiscard]] double area() const override;
    [[nodiscard]] std::string_view name() const override;
    [[nodiscard]] double width() const { return width_; }
    [[nodiscard]] double height() const { return height_; }

protected:
    double width_;
    double height_;
};

/// Sum of `area()` over shapes, dispatched virtually: the loop never tests a type tag.
[[nodiscard]] double total_area(const std::vector<std::unique_ptr<Shape>>& shapes);

}  // namespace ladder
