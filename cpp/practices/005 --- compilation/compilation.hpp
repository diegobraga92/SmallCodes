/// @file
/// Compilation model and CMake: prove the linkage rules on purpose.
///
/// * `kStep` is an `inline` variable — one entity shared by every translation unit, defined in
///   the header without violating the ODR.
/// * `tripled` is an `inline` function — same idea: the definition may appear in many TUs.
/// * `g_calls` is `extern` here and defined **once** in `compilation.cpp`.
/// * `compiled_features` reads a preprocessor macro, so the build flags change behaviour.
#pragma once

namespace ladder {

inline constexpr int kStep = 3;  // inline variable: single shared entity

inline int tripled(int value) noexcept { return value * kStep; }  // ODR-safe inline function

extern int g_calls;  // definition lives in compilation.cpp, not here

/// Uses `tripled` (inline) and increments the shared `g_calls` (extern) each call.
[[nodiscard]] int accumulate(int value) noexcept;

/// Reports the conditional-compilation level chosen by the build (default 1).
[[nodiscard]] int compiled_features() noexcept;

}  // namespace ladder
