/// @file
/// Operator overloading: a small value type with arithmetic, comparison and streaming operators
/// that stay consistent with each other (e.g. `==` and `!=`; `a + b` and `a += b`).
#pragma once

#include <iosfwd>

namespace ladder {

struct Vec2 {
    double x = 0.0;
    double y = 0.0;

    Vec2& operator+=(const Vec2& other) noexcept;
    Vec2& operator-=(const Vec2& other) noexcept;
    Vec2& operator*=(double scalar) noexcept;
};

// Free functions so both operands convert symmetrically.
[[nodiscard]] Vec2 operator+(Vec2 left, const Vec2& right) noexcept;
[[nodiscard]] Vec2 operator-(Vec2 left, const Vec2& right) noexcept;
[[nodiscard]] Vec2 operator*(Vec2 value, double scalar) noexcept;
[[nodiscard]] Vec2 operator*(double scalar, Vec2 value) noexcept;
[[nodiscard]] Vec2 operator-(Vec2 value) noexcept;
[[nodiscard]] bool operator==(const Vec2& a, const Vec2& b) noexcept;
[[nodiscard]] bool operator!=(const Vec2& a, const Vec2& b) noexcept;

/// Dot product, to show a named operation that is deliberately *not* an operator.
[[nodiscard]] double dot(const Vec2& a, const Vec2& b) noexcept;

/// `(x, y)` — defined so `EXPECT_EQ` can print a value on failure.
std::ostream& operator<<(std::ostream& out, const Vec2& value);

}  // namespace ladder
