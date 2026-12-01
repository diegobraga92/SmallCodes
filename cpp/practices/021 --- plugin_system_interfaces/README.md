# 021 — Plugin system with virtual interfaces

## Problem

Two questions that look like one:

1. **In process.** Register plugins by name behind an abstract interface, hand out instances on
   demand, run them over a line of text, and let interested code hear that the catalogue changed.
   The seeds answer this in the shape most codebases start with — `examples/factory.cpp` returns a
   raw `Document*` from `createDocument()`, and `examples/observer.cpp` holds observers by
   `shared_ptr` — and both shapes leak. Measured under `-fsanitize=address`: the factory seed
   reports `8 byte(s) leaked in 1 allocation(s)`; the observer seed, once an observer also keeps a
   `shared_ptr` back to its subject, reports `96 byte(s) leaked in 3 allocation(s)` and the
   observer's destructor never runs.
2. **Across a boundary.** A plugin that ships as a `.so` cannot be a `class` with virtual
   functions: no C++ object crosses a C ABI intact. So the same system needs a plain C struct of
   function pointers, a version number, and a rule that lets one host load an *older* plugin, a
   *newer* plugin and a *wrong-major* plugin without ever reading past the end of any of them.

The deliverable is the registry plus the validator, with the ownership, notification and version
rules pinned by tests — and the out-of-tree half (`reference/`) built and run for real: three
`.so` plugins and a `dlopen` host, one of which the host partially rejects.

## Interface

```cpp
struct SemVer { std::uint32_t major, minor; };
constexpr bool satisfies(SemVer host, SemVer required);   // major must match exactly

class IPlugin {                                            // what a plugin does
    virtual std::string_view name() const noexcept = 0;
    virtual SemVer version() const noexcept = 0;
    virtual int run(std::string_view input, std::string& out) = 0;   // bytes written, -1 on failure
};

class IPluginFactory {                                     // how one is made; the only thing stored
    virtual std::string_view name() const noexcept = 0;
    virtual SemVer version() const noexcept = 0;
    virtual SemVer minimum_host() const noexcept = 0;      // no default: silence must not compile
    virtual std::unique_ptr<IPlugin> make() const = 0;
};

class PluginObserver { virtual void on_plugin_loaded(std::string_view) = 0; /* + unloaded */ };

enum class LoadStatus { ok, duplicate, incompatible, invalid };

class PluginRegistry {
    explicit PluginRegistry(SemVer host_version);
    LoadStatus add(std::unique_ptr<IPluginFactory> factory, int priority = 0);
    bool remove(std::string_view name);
    std::unique_ptr<IPlugin> create(std::string_view name) const;   // nullptr, never throws
    std::vector<Info> catalogue() const;                            // sorted by name
    void subscribe(std::shared_ptr<PluginObserver> observer);       // stored weakly
    std::size_t subscribers();                                      // prunes, then counts
};

enum class Order { by_name, by_priority };
class Pipeline {                                           // Strategy: the comparator is data
    Pipeline(const PluginRegistry&, Order);
    std::vector<std::string> plan() const;
    std::size_t run_all(std::string_view input,
                        std::vector<std::pair<std::string, std::string>>& results) const;
};

namespace cabi {
    inline constexpr std::uint32_t kAbiMajor = 2;
    inline constexpr std::size_t kRequiredBytes = offsetof(PluginApi, create);   // 24 on x86-64

    struct PluginApi {                    // 40 bytes on x86-64, standard layout, trivially copyable
        std::uint32_t struct_size;        // the producer's sizeof: the first thing anyone reads
        std::uint32_t abi_major;
        const char* name;
        int (*run)(void* handle, const char* in, char* out, std::size_t out_size);
        void* (*create)();                // ABI 2, and added in the same release as...
        void (*destroy)(void* handle);    // ...this: whoever allocates must free
    };

    enum class Support { accepted, partial, rejected };
    struct Loaded { PluginApi api; Support support; std::string reason; bool stateful; };
    Loaded load(const void* raw);                                  // validates and copies
    int invoke(const Loaded&, std::string_view input, std::string& out);
}
```


## Why this design

1. **Three roles, three ownership rules.** The registry owns *factories* (`unique_ptr`); the caller
   owns the *instances* it asked for (`unique_ptr`); the subject owns *observers* not at all
   (`weak_ptr`). Every leak in both seeds is one of those three arrows reversed. Rejected: the
   registry holding live instances (a plugin that is never called still holds state and memory, and
   `create()` would have to clone), and a process-wide singleton registry (untestable ordering, and
   two hosts in one process become impossible).
2. **`make()` returns `unique_ptr`.** The seed's leak is not fixed here, it is deleted from the
   grammar: `createDocument()` returning `Document*` has a legal spelling that leaks, while
   `std::unique_ptr<IPlugin> make()` has none. The CRTP counter then proves the pointer really died
   — `UpperPlugin::live()` is 1 inside the scope and 0 after it, and that number is asserted.
3. **`IPlugin` is non-copyable.** A plugin instance has identity: a handle, a registration, state
   that a `destroy()` has to release. Copying it would either duplicate that state silently or
   force every implementation to write a deep copy nobody wants.
4. **`minimum_host()` has no default.** Written the other way first, with a default of `{0, 0}`:
   `satisfies` compares majors exactly, `2 != 0`, so every factory that forgot to override it became
   **incompatible** and the registry silently rejected it. One failing test, and the fix was to
   delete the default rather than special-case `{0, 0}` — a requirement nobody stated is not a
   requirement that is satisfied.
5. **Notify a copy, not the member vector.** `lock_observers()` prunes the expired entries and
   returns a `vector<shared_ptr<PluginObserver>>` that the round iterates. That copy is load
   bearing: a callback that subscribes (grows the vector), unsubscribes, or drops a sibling would
   otherwise invalidate the iterator mid-loop. Measured — iterating `observers_` directly and
   letting a callback call `subscribe()` produces `AddressSanitizer: heap-use-after-free`, `READ of
   size 8`, in `weak_ptr::lock()` inside `notify_loaded`.
6. **Expiry is the unsubscribe.** There is no `unsubscribe()` to forget to call: the registry holds
   `weak_ptr`, prunes on every notification, and `subscribers()` answers "how many are alive" after
   pruning. Cost: a prune pass per notification — O(k) with k subscribers, the same order as the
   notification itself.
7. **The comparator is data, not a template parameter.** `Pipeline(registry, Order::by_priority)`
   stores a function pointer chosen in the constructor. A template parameter would force the caller
   to pick the order at compile time; a virtual `IComparator` would allocate an object to make one
   comparison. Two static functions and a pointer cover it, and the tests run the same registry both
   ways to show the difference.
8. **CRTP, not virtual, for the counters.** `ObjectCounter<Derived>` costs one static per type and
   zero bytes per object; it exists so a test can assert *destruction* rather than infer it.
   Rejected: counting inside the registry (misses instances the caller keeps), and a virtual
   `live()` on every plugin (a vtable slot for something only tests care about).
9. **`struct_size` first, then a zero-padded copy.** The validator reads four bytes, copies
   `min(struct_size, sizeof)` into a zeroed `PluginApi`, and validates the copy. Every later read is
   in bounds by construction, so "the plugin is old and its struct ends here" becomes `partial`
   instead of undefined behaviour. Rejected: trusting `abi_major` first (a 4-byte struct has no room
   for it), and casting the plugin's pointer and reading fields directly (works on every compiler
   anyone has used, and is exactly the kind of latent UB that a UBSan run will not catch).
10. **Severity is decided by the major number.** Same major with a shorter struct: `partial` — run
    it, with fewer capabilities. Different major: `rejected`, before any other field is examined.
    Fields that allocate are added in pairs (`create`/`destroy`) so "can allocate" and "must free"
    cannot disagree across versions.
11. **The `string_view` is copied before the C call.** `string_view::data()` is not NUL-terminated;
    `invoke` materialises a `std::string` first. That one line is the difference between "works in
    every test" and "reads a byte past the end on a `string_view` of a `substr`".
12. **`invoke` brackets one call.** `create` and `destroy` surround a single `run`, so no state
    leaks between calls and no handle outlives the call that made it. A host that wants a counter to
    advance has to keep the handle alive itself: the descriptor offers the slot, the caller decides
    the lifetime, and the test pins the restart-at-one behaviour.

## Complexity

| operation | cost | note |
|---|---|---|
| `add` | O(log n) search + O(n) shift | sorted `std::vector<Entry>`; n is the plugin count, tens at most |
| `create` | O(log n) + one allocation | one `make()` per call, nothing retained |
| `remove` | O(log n) + O(n) shift + O(k) notify | k live subscribers |
| `catalogue`, `plan` | O(n) copy, O(n log n) sort | the pipeline sorts a value copy, never the registry's vector |
| `subscribe`, `subscribers` | O(1) / O(k) | `subscribers()` prunes before counting |
| notification | O(k) lock + O(k) callbacks | one `shared_ptr` copy per survivor per round |
| `cabi::load` | O(1) | one `memcpy` of at most `sizeof(PluginApi)` = **40 bytes** |
| `cabi::invoke` | O(len) | one `std::string` copy, one `create`/`destroy` pair |

A `std::map` would make `add` O(log n) with no shifting, and was rejected: it allocates a node per
entry and loses the contiguous iteration that `plan()` and the demo table rely on. At this size the
vector wins, and the sorted-vector invariant costs one `lower_bound` call per operation. Measured
constants: `sizeof(PluginApi) = 40`, mandatory prefix = `24` — so an ABI-1 plugin's struct is 16
bytes shorter, and that difference *is* the missing `create`/`destroy` pair.

## What breaks

Each row is a bug built and run, not a prediction; the quote is what the tool printed.

| # | mutation | what happens |
|---|---|---|
| A | the seed's `Document* createDocument()` with no `delete` | `AddressSanitizer: 8 byte(s) leaked in 1 allocation(s)` |
| B | the seed's observer with `shared_ptr` on both sides | `96 byte(s) leaked in 3 allocation(s)`, and `~Plugin` never printed |
| C | `struct_size == sizeof(PluginApi)` instead of `>=` | `FAIL: a bigger struct of the same major is accepted` (+3 more): every future plugin is refused |
| D | `host.major <= required.major` instead of `==` | `FAIL: a plugin needing 3.0 is refused by a 2.2 host` (+2 more): a 3.x plugin loads into a 2.x host |
| E | notify by iterating `observers_` instead of the locked copy | `AddressSanitizer: heap-use-after-free`, `READ of size 8` in `weak_ptr::lock()` from `notify_loaded` |
| F | skip `destroy` after `run` | `FAIL: and destroy() exactly once` (+1) and `16 byte(s) leaked in 4 allocation(s)`, in `abi_create` |
| G | read `api.run` before checking `struct_size` | no bad read — the zeroed copy turns it into `rejected: null name or run()` |

A and B are the seeds' own bugs, reproduced from their code before the fix. C–F are mutations of
`main.cpp` run through `--selftest` under `-fsanitize=address,undefined`; each one turns a specific
test red, which is the point of writing the assertion before the rule. E and F are only visible
because the sanitizers are on: without them E is a wrong observer count on a good day and a crash on
a bad one, and F is a silent 4-byte leak per call.

G is the interesting near-miss. Reordering the checks so `api.run` is tested before `struct_size`
does **not** read out of bounds here, because the copy was zeroed and a missing field is `nullptr`.
The failure mode is a *wrong reason* (`null name or run()` where `truncated: no run()` is the
truth), which is why the tests compare reason strings and not just the verdict. A validator that
reports the right answer for the wrong reason is one refactor away from reporting the wrong answer.


## Drills

**D08 — pattern re-derivation (Observer, Strategy, CRTP).** The three builds are the three parts
of this file: the observer channel (`PluginObserver`, `subscribe`, `notify_*`), the Strategy
(`Pipeline` plus its two comparators), and the CRTP mixin (`ObjectCounter`).

* *Build:* delete the bodies of `PluginRegistry::lock_observers`, `Pipeline::comparator` and
  `ObjectCounter`, then rewrite them from a blank page in 25 minutes against the same tests.
* *Break:* give the subject a `shared_ptr` list and let an observer keep a `shared_ptr` back to the
  registry — measured on the seed's shape, `96 byte(s) leaked in 3 allocation(s)` and the
  observer's destructor never runs. Then restore `weak_ptr` + `lock()` + prune and watch `~Plugin`
  print before `end of main`.
* *Explain:* which of the 17 patterns you would refuse to implement at work, and what CRTP buys over
  a virtual `live()` — one static per type, zero bytes per object, and no vtable slot.
* *Done when:* the unaided second Observer compiles and passes `--selftest` unchanged.

**D12 — C ABI, symbol visibility, versioning.** The in-tree half is `cabi::PluginApi` and
`load()`; the out-of-tree half is `reference/plugin_api.h`, the same six fields spelled in C.

* *Build:* the header, the three plugins and the host in `reference/` (see the transcript below).
* *Break:* delete `PLUGIN_EXPORT` from `plugin_v2.cpp` but keep `-fvisibility=hidden`. Measured:
  `dlsym` then fails with `undefined symbol: plugin_entry` and the host exits 1 — the export
  attribute and the visibility flag have to agree, or the entry point is not in the dynamic symbol
  table at all.
* *Measure:* with `-fvisibility=hidden`, `libplugin_v2.so` exports exactly **one** symbol
  (`T plugin_entry`). A file with two namespace-scope helpers of its own exports **2** symbols
  without the flag and **0** with it, so the flag is the belt to the anonymous namespace's braces.
* *Explain:* why `std::string`, exceptions and RTTI must not cross the boundary (no layout, no
  shared unwinder, no shared `type_info`), and what name mangling does to your symbol names.
* *Done when:* the versioned-struct demo works with "old caller, new library" — here, with an
  old *plugin* in a new host.

**X07 — `dlopen` plugin with a versioned C ABI.** `reference/host.cpp` is the drill, end to end.

```sh
cd reference
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v1.cpp -o libplugin_v1.so
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v2.cpp -o libplugin_v2.so
g++ -std=c++23 -fPIC -shared -fvisibility=hidden plugin_v0.cpp -o libplugin_v0.so
g++ -std=c++23 host.cpp -o host -ldl
./host ./libplugin_v1.so ./libplugin_v2.so ./libplugin_v0.so
```

Measured output, g++ 15.2.0 on x86-64 (paths shortened):

```
host: sizeof(plugin_api)=40, required=24, abi_major=2

./libplugin_v1.so
  optional plugin_metadata_v3 : missing
    dlerror: ./libplugin_v1.so: undefined symbol: plugin_metadata_v3
  verdict            : partial  (ABI 1 prefix: stateless only)
  struct_size        : 24 (host knows 40, needs 24)
  run("hello plugin") : 12 -> "HELLO PLUGIN"
  handle             : nullptr (stateless)

./libplugin_v2.so
  verdict            : accepted (full ABI 2)
  struct_size        : 40 (host knows 40, needs 24)
  run("hello plugin") : 16 -> "HELLO PLUGIN [1]"
  handle             : create/destroy used

./libplugin_v0.so
  verdict            : rejected (abi_major 1, host speaks 2)
  struct_size        : 24 (host knows 40, needs 24)
  run                : not called

ran 2 of 3 candidate plugins
```

One host binary, three plugins, three different answers: the ABI-1 *layout* under the same major
runs stateless; the current one gets a `create`/`destroy` pair; the previous *major* is refused
before a single other field is read. The `dlerror()` path is the `plugin_metadata_v3` line: an
optional symbol the host would like and can live without, reported once, because `dlerror()` reports
the last failure and must be cleared before the probe.

## Provenance

`action = new`, with two seeds, both of which are the *problem statement* rather than the answer:

| seed | what it contributes | what it gets wrong |
|---|---|---|
| `examples/factory.cpp` | creator/product split: an abstract `Document`, concrete products, an abstract `Application` that makes them | `createDocument()` returns `Document*` and `newDocument()` never deletes it: `8 byte(s) leaked in 1 allocation(s)` |
| `examples/observer.cpp` | subject/observer with `attach`/`detach`/`notify`, and the `getName()`-based detach | observers held by `shared_ptr`; an observer that needs to detach itself must keep a `shared_ptr` back to the subject, and the pair leaks `96 byte(s) in 3 allocation(s)` with neither destructor running |

`main.cpp` takes the interfaces from both seeds and rebuilds the ownership: `IPluginFactory::make()`
returns `unique_ptr`, the registry stores factories rather than instances, and the observer list is
`weak_ptr`. The versioned C ABI (`cabi`, `reference/`) has no seed: it is the part the seeds cannot
have, because `Document` with a vtable cannot cross a `dlopen` boundary.

`reference/` is new material written for this item: `plugin_api.h` (the C header), `plugin_v0.cpp`,
`plugin_v1.cpp`, `plugin_v2.cpp` (three plugins, two of them deliberately old) and `host.cpp` (the
`dlopen` host). It is excluded from the artefact contract and from `ctest` on purpose: it needs
three `g++ -shared` invocations and `-ldl`, which the umbrella build does not do, so its transcript
is quoted above rather than executed by the suite. Its own notes are in `reference/README.md`.

