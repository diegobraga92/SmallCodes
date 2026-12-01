/* plugin_api.h -- the versioned C ABI a plugin and its host agree on.
 *
 * Nothing from C++ crosses this line: no std::string, no class, no virtual table, no
 * exception, no RTTI. Only uint32_t, const char*, size_t and plain function pointers, so
 * the same header is valid C and C++ and the struct layout is the one the C ABI defines.
 *
 * The first field is the struct's own size. That single number is what lets a host tell a
 * prefix struct from a full one *without reading past the end of the bytes the plugin
 * actually built*, which is the whole trick behind "one host, two plugin versions".
 */
#ifndef PLUGIN_API_H
#define PLUGIN_API_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define PLUGIN_ABI_MAJOR 2u

typedef struct plugin_api plugin_api;

struct plugin_api {
    /* Read these two first; everything below is only valid if struct_size says so. */
    uint32_t struct_size; /* sizeof(plugin_api) in the *plugin's* build                  */
    uint32_t abi_major;   /* must equal PLUGIN_ABI_MAJOR, else the host walks away       */

    /* --- mandatory from ABI 1: a stateless transform ----------------------- */
    const char* name;
    int (*run)(void* handle, const char* in, char* out, size_t out_size);

    /* --- added in ABI 2: optional, in a pair ------------------------------- */
    /* create/destroy are added together on purpose: whoever allocates must be the one that
     * frees, so the host calls destroy() and never delete/delete[] on plugin memory. */
    void* (*create)(void);
    void (*destroy)(void* handle);
};

/* The one symbol a plugin must export. It returns a pointer to a static descriptor, so the
 * host never owns plugin memory here. */
typedef const plugin_api* (*plugin_entry_fn)(void);

#define PLUGIN_ENTRY_SYMBOL "plugin_entry"

#if defined(_WIN32)
#  define PLUGIN_EXPORT __declspec(dllexport)
#else
#  define PLUGIN_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* PLUGIN_API_H */
