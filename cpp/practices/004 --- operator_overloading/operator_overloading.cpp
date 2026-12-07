/// @file
#include "operator_overloading.hpp"

#include <ostream>

namespace ladder {

Vec2& Vec2::operator+=(const Vec2& other) noexcept {
    x += other.x;
    y += other.y;
    return *this;
}

Vec2& Vec2::operator-=(const Vec2& other) noexcept {
    x -= other.x;
    y -= other.y;
    return *this;
}

Vec2& Vec2::operator*=(double scalar) noexcept {
    x *= scalar;
    y *= scalar;
    return *this;
}

Vec2 operator+(Vec2 left, const Vec2& right) noexcept { return left += right; }
Vec2 operator-(Vec2 left, const Vec2& right) noexcept { return left -= right; }
Vec2 operator*(Vec2 value, double scalar) noexcept { return value *= scalar; }
Vec2 operator*(double scalar, Vec2 value) noexcept { return value *= scalar; }
Vec2 operator-(Vec2 value) noexcept { return Vec2{-value.x, -value.y}; }

bool operator==(const Vec2& a, const Vec2& b) noexcept { return a.x == b.x && a.y == b.y; }
bool operator!=(const Vec2& a, const Vec2& b) noexcept { return !(a == b); }

double dot(const Vec2& a, const Vec2& b) noexcept { return a.x * b.x + a.y * b.y; }

std::ostream& operator<<(std::ostream& out, const Vec2& value) {
    return out << '(' << value.x << ", " << value.y << ')';
}

}  // namespace ladder
