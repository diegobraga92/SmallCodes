// An "older" plugin: same ABI major, layout that stops before create/destroy. The host may
// use it, but only in the stateless way -- and the only thing that says so is struct_size.
#include "plugin_api.h"

#include <cctype>
#include <cstdint>
#include <cstddef>

namespace {

int run_upper(void* /*handle*/, const char* in, char* out, std::size_t out_size) {
    std::size_t i = 0;
    for (; in[i] != '\0' && i + 1 < out_size; ++i) {
        out[i] = static_cast<char>(std::toupper(static_cast<unsigned char>(in[i])));
    }
    out[i] = '\0';
    return static_cast<int>(i);
}

// sizeof the descriptor *would* have been when this plugin was built: the mandatory prefix.
constexpr std::size_t kPrefixBytes = offsetof(plugin_api, create);

// The trailing nulls are here only because this file includes the current header. They are
// past struct_size, so the host must never read them -- writing nullptr there is a courtesy,
// not a contract.
const plugin_api kApi = {
    static_cast<std::uint32_t>(kPrefixBytes),
    PLUGIN_ABI_MAJOR, /* same major: the layout only grew additively */
    "upper-v1",
    &run_upper,
    nullptr, /* create  -- beyond struct_size */
    nullptr, /* destroy -- beyond struct_size */
};

}  // namespace

extern "C" PLUGIN_EXPORT const plugin_api* plugin_entry(void) { return &kApi; }
