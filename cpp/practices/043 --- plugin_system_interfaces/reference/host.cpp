// host.cpp -- the other side of the boundary: dlopen, validate, run, close.
//
// The host owns no plugin class, includes no plugin header beyond the C ABI, and knows the
// plugin only as `struct plugin_api`. Everything it needs in order to be safe is in the two
// numbers at the front of that struct.
#include "plugin_api.h"

#include <dlfcn.h>

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

namespace {

constexpr std::size_t kMinStructSize = 2 * sizeof(std::uint32_t);  /* struct_size + abi_major */
constexpr std::size_t kRequiredBytes = offsetof(plugin_api, create); /* through run()        */

enum class Support { accepted, partial, rejected };

const char* support_name(Support support) {
    switch (support) {
        case Support::accepted: return "accepted";
        case Support::partial: return "partial ";
        case Support::rejected: return "rejected";
    }
    return "?";
}

struct Verdict {
    Support support = Support::rejected;
    std::string reason;
    bool stateful = false;
};

/// Validate a descriptor. Before it has checked anything, the only bytes this function may
/// trust are the first four: `struct_size` itself. Everything else is copied into a zeroed
/// plugin_api -- at most `struct_size` bytes of it -- and read from the copy, so a short
/// struct can never be walked past its end.
Verdict inspect(const void* raw) {
    std::uint32_t struct_size = 0;
    std::memcpy(&struct_size, raw, sizeof struct_size);

    plugin_api api{};
    const std::size_t copy = struct_size < sizeof api ? struct_size : sizeof api;
    std::memcpy(&api, raw, copy);

    if (struct_size < kMinStructSize) {
        return {Support::rejected, "truncated: no room for abi_major", false};
    }
    if (api.abi_major != PLUGIN_ABI_MAJOR) {
        return {Support::rejected,
                "abi_major " + std::to_string(api.abi_major) + ", host speaks " +
                    std::to_string(PLUGIN_ABI_MAJOR),
                false};
    }
    if (struct_size < kRequiredBytes) {
        return {Support::rejected, "truncated: no run()", false};
    }
    if (api.name == nullptr || api.run == nullptr) {
        return {Support::rejected, "null name or run()", false};
    }
    const bool stateful =
        struct_size >= sizeof(plugin_api) && api.create != nullptr && api.destroy != nullptr;
    return {stateful ? Support::accepted : Support::partial,
            stateful ? "full ABI 2" : "ABI 1 prefix: stateless only", stateful};
}


/// Run one call. `std::string` is fine *here* -- it is inside the host, and only `char*`
/// reaches the plugin.
int call(const plugin_api& api, bool stateful, const char* input, std::string& out) {
    char buffer[128] = {};
    void* handle = stateful ? api.create() : nullptr;
    const int rc = api.run(handle, input, buffer, sizeof buffer);
    if (stateful) api.destroy(handle); /* whoever allocated frees: never delete plugin state */
    out.assign(buffer);
    return rc;
}

/// `dlsym` returns void*, and ISO C++ forbids casting that to a function pointer. The
/// standard-blessed spelling is a memcpy through a variable of the right type; POSIX
/// guarantees the sizes match, which the static_assert pins.
plugin_entry_fn load_entry(void* library) {
    void* symbol = dlsym(library, PLUGIN_ENTRY_SYMBOL);
    if (symbol == nullptr) return nullptr;
    plugin_entry_fn entry = nullptr;
    static_assert(sizeof entry == sizeof symbol,
                  "POSIX guarantees a void* fits a function pointer");
    std::memcpy(&entry, &symbol, sizeof entry);
    return entry;
}

/// The optional-symbol path: a symbol the host would like but can live without is probed
/// with dlerror() cleared first, because dlerror() reports the *last* failure, not the last
/// call.
void probe_optional(void* library, bool& reported) {
    dlerror();
    (void)dlsym(library, "plugin_metadata_v3");
    const char* error = dlerror();
    if (error != nullptr && !reported) {
        std::printf("  optional plugin_metadata_v3 : missing\n    dlerror: %s\n", error);
        reported = true;
    }
}

}  // namespace

int main(int argc, char** argv) {
    if (argc < 2) {
        std::fprintf(stderr, "usage: %s <plugin.so> [more.so ...]\n", argv[0]);
        return 2;
    }

    std::printf("host: sizeof(plugin_api)=%zu, required=%zu, abi_major=%u\n\n",
                sizeof(plugin_api), kRequiredBytes, static_cast<unsigned>(PLUGIN_ABI_MAJOR));

    bool reported_missing = false;
    int ran = 0;
    for (int i = 1; i < argc; ++i) {
        std::printf("%s\n", argv[i]);
        void* library = dlopen(argv[i], RTLD_NOW | RTLD_LOCAL);
        if (library == nullptr) {
            std::printf("  dlopen             : FAILED -- %s\n\n", dlerror());
            continue;
        }
        probe_optional(library, reported_missing);

        dlerror();
        const plugin_entry_fn entry = load_entry(library);
        if (entry == nullptr) {
            std::printf("  dlsym              : FAILED -- %s\n\n", dlerror());
            dlclose(library);
            continue;
        }

        const plugin_api* api = entry();
        const Verdict verdict = inspect(api);
        std::printf("  verdict            : %s (%s)\n", support_name(verdict.support),
                    verdict.reason.c_str());
        std::printf("  struct_size        : %u (host knows %zu, needs %zu)\n", api->struct_size,
                    sizeof(plugin_api), kRequiredBytes);

        if (verdict.support == Support::rejected) {
            std::printf("  run                : not called\n\n");
            dlclose(library);
            continue;
        }

        std::string out;
        const int rc = call(*api, verdict.stateful, "hello plugin", out);
        std::printf("  run(\"hello plugin\") : %d -> \"%s\"\n", rc, out.c_str());
        std::printf("  handle             : %s\n\n",
                    verdict.stateful ? "create/destroy used" : "nullptr (stateless)");
        ++ran;
        dlclose(library);
    }

    std::printf("ran %d of %d candidate plugins\n", ran, argc - 1);
    return ran > 0 ? 0 : 1;
}
