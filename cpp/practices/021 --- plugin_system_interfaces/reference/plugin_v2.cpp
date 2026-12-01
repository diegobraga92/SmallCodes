// A current (ABI 2) plugin: every field present, and stateful through create/destroy.
#include "plugin_api.h"

#include <cctype>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <new>

namespace {

// The plugin's private state. Its type is invisible to the host on purpose: the host only
// ever sees the `void*` handle and the two function pointers that know what it means.
struct State {
    unsigned calls;
};

void* create_state(void) { return new (std::nothrow) State{0}; }

void destroy_state(void* handle) { delete static_cast<State*>(handle); }

int run_upper_counted(void* handle, const char* in, char* out, std::size_t out_size) {
    auto* state = static_cast<State*>(handle);
    const unsigned call = state != nullptr ? ++state->calls : 0u;

    std::size_t i = 0;
    for (; in[i] != '\0' && i + 1 < out_size; ++i) {
        out[i] = static_cast<char>(std::toupper(static_cast<unsigned char>(in[i])));
    }
    out[i] = '\0';
    if (state != nullptr && i + 8 < out_size) {
        i += static_cast<std::size_t>(
            std::snprintf(out + i, out_size - i, " [%u]", call));
    }
    return static_cast<int>(i);
}

const plugin_api kApi = {
    static_cast<std::uint32_t>(sizeof(plugin_api)),
    PLUGIN_ABI_MAJOR,
    "upper-v2",
    &run_upper_counted,
    &create_state,
    &destroy_state,
};

}  // namespace

extern "C" PLUGIN_EXPORT const plugin_api* plugin_entry(void) { return &kApi; }
