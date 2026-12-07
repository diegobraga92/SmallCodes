/// @file
/// The *only* definition of `g_calls`.  If this were also defined in a header, the linker would
/// see multiple definitions; `extern` in the header + one definition here is the contract.
#include "compilation.hpp"

namespace ladder {

int g_calls = 0;

int accumulate(int value) noexcept {
    ++g_calls;                 // mutate the shared, single-definition global
    return tripled(value) + g_calls;  // tripled is inline, resolved in this TU
}

int compiled_features() noexcept {
#if defined(LADDER_FEATURE_LEVEL) && LADDER_FEATURE_LEVEL >= 2
    return 2;
#else
    return 1;
#endif
}

}  // namespace ladder
