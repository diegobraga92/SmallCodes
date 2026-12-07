/// @file
#include <memory>
#include <numbers>
#include <vector>

#include <gtest/gtest.h>

#include "inheritance_polymorphism.hpp"

namespace {

TEST(Shapes, ConcreteAreasUseTheirOwnFormula) {
    const ladder::Circle circle(2.0);
    EXPECT_DOUBLE_EQ(circle.area(), std::numbers::pi * 4.0);
    EXPECT_EQ(circle.name(), "circle");

    const ladder::Rectangle rectangle(3.0, 4.0);
    EXPECT_DOUBLE_EQ(rectangle.area(), 12.0);
    EXPECT_EQ(rectangle.name(), "rectangle");
}

TEST(Shapes, VirtualDispatchThroughBasePointers) {
    std::vector<std::unique_ptr<ladder::Shape>> shapes;
    shapes.push_back(std::make_unique<ladder::Circle>(1.0));
    shapes.push_back(std::make_unique<ladder::Rectangle>(2.0, 3.0));

    // the vector stores Shape*, yet each element reports its own area and name.
    EXPECT_DOUBLE_EQ(ladder::total_area(shapes), std::numbers::pi + 6.0);
    EXPECT_EQ(shapes.at(0)->name(), "circle");
    EXPECT_EQ(shapes.at(1)->name(), "rectangle");
}

TEST(Shapes, PointerToBaseInvokesTheDerivedOverride) {
    std::unique_ptr<ladder::Shape> shape = std::make_unique<ladder::Rectangle>(5.0, 2.0);
    EXPECT_DOUBLE_EQ(shape->area(), 10.0);
}

TEST(Shapes, EmptyCollectionTotalsZero) {
    const std::vector<std::unique_ptr<ladder::Shape>> none;
    EXPECT_DOUBLE_EQ(ladder::total_area(none), 0.0);
}

}  // namespace
