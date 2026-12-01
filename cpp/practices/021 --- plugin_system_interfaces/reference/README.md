# reference — the other side of the FFI boundary

The item's `main.cpp` is the in-process registry plus the *validator* for a versioned C ABI. These
files are what the validator is validating: real shared objects, loaded with `dlopen`, built and run
by hand. Nothing here is compiled by the umbrella CMake project or executed by `ctest` — it needs
three `g++ -shared` invocations and `-ldl` — so it is context material, not part of the contract.

| File | Role |
|---|---|
| `plugin_api.h` | the C header: `struct plugin_api`, `PLUGIN_ABI_MAJOR`, `PLUGIN_EXPORT`, `PLUGIN_ENTRY_SYMBOL`. Valid C and C++, and the twin of `ladder::cabi::PluginApi` in `main.cpp` |
| `plugin_v1.cpp` | an "older" plugin: `struct_size = 24`, the mandatory prefix only, so the host may run it stateless |
| `plugin_v2.cpp` | a current plugin: `struct_size = 40`, `create`/`destroy` present, private heap state behind a `void*` |
| `plugin_v0.cpp` | a plugin from the previous ABI *major*: refused outright, before any other field is read |
| `host.cpp` | the loader: `dlopen` + `dlsym`, validate `struct_size`, run, `dlclose`, plus the `dlerror()` path |

## Building and running

Everything below was executed on Linux with g++ 15.2.0; this is the transcript, not a suggestion.

```sh
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v1.cpp -o libplugin_v1.so
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v2.cpp -o libplugin_v2.so
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v0.cpp -o libplugin_v0.so
g++ -std=c++23 host.cpp -o host -ldl
./host ./libplugin_v1.so ./libplugin_v2.so ./libplugin_v0.so
```

```
host: sizeof(plugin_api)=40, required=24, abi_major=2

./libplugin_v1.so
  optional plugin_metadata_v3 : missing
    dlerror: ./libplugin_v1.so: undefined symbol: plugin_metadata_v3
  verdict            : partial  (ABI 1 prefix: stateless only)
  struct_size        : 24 (host knows 40, needs 24)
  run("hello plugin") : 12 -> "HELLO PLUGIN"
  handle             : nullptr (stateless)
...
ran 2 of 3 candidate plugins
```

`./host` with no arguments prints its usage and exits 2; a path that does not exist produces
`dlopen : FAILED -- ./missing.so: cannot open shared object file: No such file or directory` and the
loop moves on to the next candidate.

## What the numbers mean

* **`struct_size` is the whole trick.** 24 is `offsetof(plugin_api, create)`: everything up to and
  including `run`. A host that sees 24 knows the two slots after it were never built, so it uses the
  stateless path and never touches them. 40 is `sizeof(plugin_api)` with the ABI-2 tail.
* **`partial` is a verdict, not a failure.** The v1 plugin does its job; the host simply has fewer
  knobs. Refusing it would break every plugin built last year for no gain.
* **`abi_major` outranks `struct_size`.** `plugin_v0.cpp` also has a 24-byte prefix, and is rejected
  anyway: a different major means the fields that *are* present may mean something else, so no
  amount of length checking helps.
* **The optional symbol is probed, not required.** `plugin_metadata_v3` is a field's worth of
  forward planning: absent everywhere today, and the host still works. `dlerror()` is cleared first
  because it reports the last failure, not the last call.

## Two measurements worth keeping

**Visibility.** With `-fvisibility=hidden`, `libplugin_v2.so` exports exactly one dynamic symbol:

```sh
$ nm -D --defined-only libplugin_v2.so
0000000000001328 T plugin_entry
```

A translation unit with two namespace-scope helpers exports 2 symbols without the flag and **0**
with it, so the flag is the belt to the anonymous namespace's braces — and the export attribute is
the only reason `plugin_entry` survives it.

**The export attribute and the flag must agree.** Deleting `PLUGIN_EXPORT` from `plugin_entry` while
keeping `-fvisibility=hidden` does not fail to build. It fails to *load*:

```
./libnoexport.so
  dlsym              : FAILED -- ./libnoexport.so: undefined symbol: plugin_entry

ran 0 of 1 candidate plugins
```

## Notes on the code

* `dlsym` returns `void*`, and ISO C++ forbids casting that to a function pointer. `load_entry()`
  `memcpy`s it through a variable of the right type, with a `static_assert` on the sizes that POSIX
  guarantees. A `reinterpret_cast` here compiles everywhere and is `-Wpedantic` UB.
* `plugin_v1.cpp` declares the full `plugin_api` and sets `struct_size` to the prefix length, which
  is exactly what a binary built against the older header looks like. The trailing nulls are a
  courtesy: they are past `struct_size`, so the host must never read them.
* `plugin_v2.cpp` allocates its `State` in `create` and frees it in `destroy`, both inside the
  plugin. The host receives a `void*` and never calls `delete` on it — on Windows a different CRT
  heap makes that difference fatal rather than merely wrong.
* `host.cpp` copies at most `struct_size` bytes into a zeroed `plugin_api` before reading anything
  else, which is the same rule `cabi::load()` implements in the item, and the reason a short struct
  cannot be walked past its end.
