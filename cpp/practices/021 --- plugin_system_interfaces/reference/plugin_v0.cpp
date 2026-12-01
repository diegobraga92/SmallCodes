// A plugin from the previous ABI *major*: rejected outright, before any other field is read.
// Keeping the file shows the difference between "same major, shorter struct" (usable, partial)
// and "different major" (not usable at all): only the second is a hard refusal.
#include "plugin_api.h"

#include <cstddef>
#include <cstdint>
#include <cstring>

namespace {

int run_reverse(void* /*handle*/, const char* in, char* out, std::size_t out_size) {
    const std::size_t n = std::strlen(in);
    if (n + 1 > out_size) return -1;
    for (std::size_t i = 0; i < n; ++i) out[i] = in[n - 1 - i];
    out[n] = '\0';
    return static_cast<int>(n);
}

const plugin_api kApi = {
    static_cast<std::uint32_t>(offsetof(plugin_api, create)),
    1u, /* abi_major: the host speaks 2 and refuses to guess */
    "reverse-v0",
    &run_reverse,
    nullptr,
    nullptr,
};

}  // namespace

extern "C" PLUGIN_EXPORT const plugin_api* plugin_entry(void) { return &kApi; }
