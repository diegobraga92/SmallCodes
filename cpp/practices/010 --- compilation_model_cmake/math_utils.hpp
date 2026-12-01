#pragma once

#define LADDER_MAX(a, b) ((a) > (b) ? (a) : (b))

namespace ladder {
inline constexpr int kScale = 3;
extern const char* module_name;

#if defined(__GNUC__)
inline constexpr bool kGnuCompiler = true;
#else
inline constexpr bool kGnuCompiler = false;
#endif

[[nodiscard]] int triple(int value);
}  // namespace ladder
