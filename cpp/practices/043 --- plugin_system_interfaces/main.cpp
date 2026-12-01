/// @file
/// A plugin system behind virtual interfaces -- and the versioned C ABI that has to exist the
/// moment a plugin stops being an object in your binary and becomes a `.so` somebody else builds.
///
/// * **Three interfaces, not one.** `IPlugin` says what a plugin *does*, `IPluginFactory` says how
///   one is *made* -- and the factory is the only thing the registry stores, so a catalogue costs
///   one small object per plugin instead of a live instance per plugin. `PluginObserver` is the
///   third: whoever wants to know that the catalogue changed.
/// * **Ownership runs one way.** The registry owns factories (`unique_ptr`), the caller owns the
///   instances it creates (`unique_ptr`), and the subject holds observers *weakly*. Every leak in
///   this file's two seeds comes from getting one of those three arrows backwards.
/// * **The seed leaks, and it is measurable.** `examples/factory.cpp` has `createDocument()`
///   return a raw `Document*` that `newDocument()` never deletes: the original shape under
///   `-fsanitize=address` reports *8 byte(s) leaked in 1 allocation(s)*. Returning
///   `std::unique_ptr<IPlugin>` from `make()` makes that leak unrepresentable rather than fixed,
///   and the CRTP `ObjectCounter` mixin counts live instances so a test can prove the count
///   returns to zero instead of trusting the comment.
/// * **`shared_ptr` on both sides of an observer relationship is a leak, not a design.**
///   `examples/observer.cpp` keeps `shared_ptr<Observer>` in the subject while an observer that
///   needs to detach itself keeps a `shared_ptr` back to the subject: measured, that shape leaks
///   *96 byte(s) in 3 allocation(s)* and the observer's destructor never runs. The fix is
///   `std::weak_ptr` in the subject, `lock()` at notification time, and a prune step -- and the
///   item ships the counter that shows the destructor *did* run.
/// * **Notification must not iterate a container a callback can mutate.** Expired observers are
///   pruned first, then the survivors are locked into a local `vector<shared_ptr>` and *that* is
///   iterated. An observer that drops its only reference to a sibling inside its own callback is
///   therefore safe: the sibling is destroyed when the round ends and pruned before the next one.
///   Removal taking effect at the *end* of the round is a deliberate, tested semantic.
/// * **The version gate belongs at registration, not at use.** A plugin declares the *minimum
///   host* it needs; the registry owns the host's version and refuses `incompatible` in `add()`,
///   so no call site ever has to ask "is this plugin new enough?".
/// * **Load order is a runtime decision.** `Pipeline` takes an `Order` and stores the comparator it
///   picked, so the same registry can be planned by name or by priority without a template
///   parameter and without recompiling the plugin.
/// * **The C ABI is a different world.** No virtual functions, no `std::string`, no exception, no
///   RTTI crosses it: `struct PluginApi` is plain C, every field is a `uint32_t`, a `const char*`
///   or a function pointer, and `struct_size` is the *only* field a host may read before it has
///   validated anything. That single number is what lets one binary load an older plugin, a newer
///   plugin and a wrong-major plugin without ever reading past the end of any of them.
/// * **The host copies, then reads.** `inspect()` copies at most `min(struct_size, sizeof)` bytes
///   into a zeroed `PluginApi` of its own and validates the copy, so the struct a caller passes
///   around is always the host's -- never plugin memory whose extent it merely believes.
/// * **Fields that can allocate must grow in pairs.** `create` and `destroy` arrived in the same
///   version on purpose: whoever allocates has to be the one that frees (a different CRT heap on
///   Windows is the practical reason), so "can allocate" and "must free" can never disagree.
/// * **The major number decides how bad a mismatch is.** Same major with a shorter struct is
///   `partial` -- usable, with fewer capabilities. A different major is `rejected`, before any
///   other field is read. Nothing in between is allowed to be a guess.
///
/// `reference/` holds the out-of-tree half of the story: three real `.so` plugins, a `dlopen` host,
/// and the transcript of them running (see the README's Drills section). This translation unit
/// pins the rules those binaries obey.

#include <algorithm>
#include <cctype>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <functional>
#include <memory>
#include <string>
#include <string_view>
#include <type_traits>
#include <utility>
#include <vector>

namespace ladder {

/// Semantic version of a plugin, or of the host's plugin API. `major` is a promise: a different
/// major means the contract changed, and no numeric comparison can rescue that.
struct SemVer {
    std::uint32_t major{0};
    std::uint32_t minor{0};

    friend constexpr bool operator==(const SemVer&, const SemVer&) = default;
    friend constexpr auto operator<=>(const SemVer&, const SemVer&) = default;
};

/// "Can a host speaking `host` run a plugin that requires at least `required`?"
/// The major must match exactly; the minor only has to be new enough. Comparing majors with `<`
/// instead is the classic version-gate bug: it lets a 3.x plugin into a 4.x host, which is
/// exactly the direction the incompatibility runs.
[[nodiscard]] constexpr bool satisfies(SemVer host, SemVer required) noexcept {
    return host.major == required.major && host.minor >= required.minor;
}

/// What a plugin *does*. Non-copyable on purpose: a plugin instance has identity (state, a handle,
/// a registration), so it is held and passed as `unique_ptr`, never copied by value.
class IPlugin {
public:
    IPlugin(const IPlugin&) = delete;
    IPlugin& operator=(const IPlugin&) = delete;

    [[nodiscard]] virtual std::string_view name() const noexcept = 0;
    [[nodiscard]] virtual SemVer version() const noexcept = 0;

    /// Runs the plugin over `input`, appending the result to `out`, and returns the number of
    /// output bytes (negative on failure). `std::string` in the signature is fine *here*: this is
    /// the in-process interface. The C ABI at the bottom of the file is where it stops being fine.
    virtual int run(std::string_view input, std::string& out) = 0;

    /// Public and virtual: `unique_ptr<IPlugin>` has to be able to delete through the base.
    virtual ~IPlugin() = default;

protected:
    IPlugin() = default;
};

/// How a plugin is made. This is the only thing the registry stores.
class IPluginFactory {
public:
    IPluginFactory(const IPluginFactory&) = delete;
    IPluginFactory& operator=(const IPluginFactory&) = delete;

    [[nodiscard]] virtual std::string_view name() const noexcept = 0;
    [[nodiscard]] virtual SemVer version() const noexcept = 0;

    /// The minimum host version this plugin was built against. Declared by the factory because the
    /// registry has to decide *before* constructing anything -- and declared as a pure virtual with
    /// no default on purpose: a defaulted `{0, 0}` would compare unequal to every real host major
    /// and silently make each plugin that forgot to override it "incompatible".
    [[nodiscard]] virtual SemVer minimum_host() const noexcept = 0;

    /// A fresh instance, or nullptr. Returning `unique_ptr` is the seed's leak, removed by
    /// construction: there is no spelling of this function that hands out a pointer nobody owns.
    [[nodiscard]] virtual std::unique_ptr<IPlugin> make() const = 0;

    virtual ~IPluginFactory() = default;

protected:
    IPluginFactory() = default;
};

/// A CRTP mixin that counts instances of one concrete type -- no virtual call, no registry, one
/// static per `Derived`. Used by the tests to prove that a `unique_ptr` actually destroyed things.
template <class Derived>
class ObjectCounter {
public:
    [[nodiscard]] static std::size_t live() noexcept { return live_; }
    [[nodiscard]] static std::size_t made() noexcept { return made_; }

    /// Only meaningful while nothing of this type is alive: resetting under a live instance would
    /// be the test measuring its own bookkeeping.
    static void reset() noexcept {
        live_ = 0;
        made_ = 0;
    }

protected:
    ObjectCounter() noexcept { bump(); }
    ObjectCounter(const ObjectCounter&) noexcept { bump(); }
    ObjectCounter(ObjectCounter&&) noexcept { bump(); }
    ObjectCounter& operator=(const ObjectCounter&) noexcept = default;
    ObjectCounter& operator=(ObjectCounter&&) noexcept = default;
    ~ObjectCounter() { --live_; }

private:
    static void bump() noexcept {
        ++live_;
        ++made_;
    }

    static inline std::size_t live_ = 0;
    static inline std::size_t made_ = 0;
};

/// Whoever wants to know that the catalogue changed. The registry holds these *weakly*, so an
/// observer that is destroyed unsubscribes itself -- there is no `unsubscribe` to forget.
class PluginObserver {
public:
    virtual ~PluginObserver() = default;
    virtual void on_plugin_loaded(std::string_view name) = 0;
    virtual void on_plugin_unloaded(std::string_view name) = 0;
};

enum class LoadStatus { ok, duplicate, incompatible, invalid };

[[nodiscard]] const char* to_string(LoadStatus status) noexcept {
    switch (status) {
        case LoadStatus::ok: return "ok";
        case LoadStatus::duplicate: return "duplicate";
        case LoadStatus::incompatible: return "incompatible";
        case LoadStatus::invalid: return "invalid";
    }
    return "?";
}

/// The catalogue. Owns factories, hands out instances, and tells observers about both.
class PluginRegistry {
public:
    /// What the pipeline sorts on. A plain value type: the registry lends its catalogue, never its
    /// factories.
    struct Info {
        std::string name;
        SemVer version;
        int priority;
    };

    explicit PluginRegistry(SemVer host_version) noexcept : host_(host_version) {}

    PluginRegistry(const PluginRegistry&) = delete;
    PluginRegistry& operator=(const PluginRegistry&) = delete;

    /// Registers a factory. Fails *before* storing anything when the host is too old, so an
    /// incompatible plugin is never half-present in the catalogue.
    LoadStatus add(std::unique_ptr<IPluginFactory> factory, int priority = 0);

    /// Erases first, then notifies: an observer that asks `contains()` from its callback sees the
    /// post-state, not a name that is already gone.
    bool remove(std::string_view name);

    /// A fresh instance, or nullptr when no such plugin is registered (or `make()` declined).
    [[nodiscard]] std::unique_ptr<IPlugin> create(std::string_view name) const;

    [[nodiscard]] std::vector<Info> catalogue() const;
    [[nodiscard]] std::size_t size() const noexcept { return entries_.size(); }
    [[nodiscard]] bool contains(std::string_view name) const;

    void subscribe(std::shared_ptr<PluginObserver> observer);

    /// Live subscriber count. Non-const because asking prunes the expired ones.
    [[nodiscard]] std::size_t subscribers();

private:
    struct Entry {
        Info info;
        std::unique_ptr<IPluginFactory> factory;
    };

    [[nodiscard]] static bool name_less(const Entry& entry, std::string_view key) noexcept {
        return entry.info.name < key;
    }

    [[nodiscard]] std::vector<std::shared_ptr<PluginObserver>> lock_observers();
    void notify_loaded(std::string_view name);
    void notify_unloaded(std::string_view name);

    SemVer host_;
    std::vector<Entry> entries_;  ///< sorted by name: deterministic order, O(log n) lookup
    std::vector<std::weak_ptr<PluginObserver>> observers_;
};

LoadStatus PluginRegistry::add(std::unique_ptr<IPluginFactory> factory, int priority) {
    if (!factory) return LoadStatus::invalid;
    const std::string name(factory->name());  // copied: the unique_ptr below is about to move
    if (name.empty()) return LoadStatus::invalid;
    if (!satisfies(host_, factory->minimum_host())) return LoadStatus::incompatible;

    const auto position = std::lower_bound(entries_.begin(), entries_.end(), name, name_less);
    if (position != entries_.end() && position->info.name == name) return LoadStatus::duplicate;

    Entry entry{Info{name, factory->version(), priority}, std::move(factory)};
    entries_.insert(position, std::move(entry));
    notify_loaded(name);
    return LoadStatus::ok;
}

bool PluginRegistry::remove(std::string_view name) {
    const auto position = std::lower_bound(entries_.begin(), entries_.end(), name, name_less);
    if (position == entries_.end() || position->info.name != name) return false;
    entries_.erase(position);
    notify_unloaded(name);
    return true;
}

std::unique_ptr<IPlugin> PluginRegistry::create(std::string_view name) const {
    const auto position = std::lower_bound(entries_.begin(), entries_.end(), name, name_less);
    if (position == entries_.end() || position->info.name != name) return nullptr;
    return position->factory->make();
}

std::vector<PluginRegistry::Info> PluginRegistry::catalogue() const {
    std::vector<Info> infos;
    infos.reserve(entries_.size());
    for (const Entry& entry : entries_) infos.push_back(entry.info);
    return infos;
}

bool PluginRegistry::contains(std::string_view name) const {
    const auto position = std::lower_bound(entries_.begin(), entries_.end(), name, name_less);
    return position != entries_.end() && position->info.name == name;
}

void PluginRegistry::subscribe(std::shared_ptr<PluginObserver> observer) {
    if (observer) observers_.push_back(std::move(observer));
}

std::size_t PluginRegistry::subscribers() {
    (void)lock_observers();  // pruning is the side effect being asked about
    return observers_.size();
}

/// Prune, then lock. The returned vector owns a `shared_ptr` per survivor, which is what makes a
/// callback free to subscribe, unsubscribe or destroy anything: this round iterates a *copy* of
/// the list, so nothing a callback does can invalidate an iterator.
std::vector<std::shared_ptr<PluginObserver>> PluginRegistry::lock_observers() {
    std::erase_if(observers_,
                  [](const std::weak_ptr<PluginObserver>& weak) { return weak.expired(); });
    std::vector<std::shared_ptr<PluginObserver>> live;
    live.reserve(observers_.size());
    for (const std::weak_ptr<PluginObserver>& weak : observers_) {
        if (auto strong = weak.lock()) live.push_back(std::move(strong));
    }
    return live;
}

void PluginRegistry::notify_loaded(std::string_view name) {
    for (const std::shared_ptr<PluginObserver>& observer : lock_observers()) {
        observer->on_plugin_loaded(name);
    }
}

void PluginRegistry::notify_unloaded(std::string_view name) {
    for (const std::shared_ptr<PluginObserver>& observer : lock_observers()) {
        observer->on_plugin_unloaded(name);
    }
}

enum class Order { by_name, by_priority };

/// Load order as a runtime policy. The comparator is chosen in the constructor and stored in a
/// function pointer, so one binary can plan the same catalogue two ways -- a template parameter
/// would force a recompile, and a virtual `IComparator` would allocate for one comparison.
class Pipeline {
public:
    Pipeline(const PluginRegistry& registry, Order order) noexcept
        : registry_(&registry), before_(comparator(order)) {}

    /// The plugin names in the order this pipeline would run them.
    [[nodiscard]] std::vector<std::string> plan() const;

    /// Creates and runs every plugin whose `run` succeeds, appending `{name, output}` to
    /// `results`. Returns how many produced output. Failures are skipped, not fatal: one bad
    /// plugin must not stop the pipeline.
    std::size_t run_all(std::string_view input,
                        std::vector<std::pair<std::string, std::string>>& results) const;

private:
    using Less = bool (*)(const PluginRegistry::Info&, const PluginRegistry::Info&);

    [[nodiscard]] static Less comparator(Order order) noexcept;
    [[nodiscard]] static bool by_name(const PluginRegistry::Info& a,
                                      const PluginRegistry::Info& b) noexcept;
    [[nodiscard]] static bool by_priority(const PluginRegistry::Info& a,
                                          const PluginRegistry::Info& b) noexcept;

    const PluginRegistry* registry_;
    Less before_;
};

Pipeline::Less Pipeline::comparator(Order order) noexcept {
    switch (order) {
        case Order::by_name: return &Pipeline::by_name;
        case Order::by_priority: return &Pipeline::by_priority;
    }
    return &Pipeline::by_name;
}

bool Pipeline::by_name(const PluginRegistry::Info& a, const PluginRegistry::Info& b) noexcept {
    return a.name < b.name;
}

/// Higher priority first; ties fall back to the name so the order is total and reproducible.
bool Pipeline::by_priority(const PluginRegistry::Info& a, const PluginRegistry::Info& b) noexcept {
    if (a.priority != b.priority) return a.priority > b.priority;
    return a.name < b.name;
}

std::vector<std::string> Pipeline::plan() const {
    std::vector<PluginRegistry::Info> infos = registry_->catalogue();
    std::stable_sort(infos.begin(), infos.end(), before_);
    std::vector<std::string> names;
    names.reserve(infos.size());
    for (const PluginRegistry::Info& info : infos) names.push_back(info.name);
    return names;
}

std::size_t Pipeline::run_all(std::string_view input,
                              std::vector<std::pair<std::string, std::string>>& results) const {
    std::size_t ran = 0;
    for (const std::string& name : plan()) {
        const std::unique_ptr<IPlugin> plugin = registry_->create(name);
        if (!plugin) continue;  // the factory declined, or the entry went away mid-flight
        std::string out;
        if (plugin->run(input, out) >= 0) {
            results.emplace_back(name, std::move(out));
            ++ran;
        }
    }
    return ran;
}

/// The C ABI: the shape a plugin has once it is a `.so` built by somebody else.
///
/// The twin of this namespace is `reference/plugin_api.h` -- the same six fields, spelled in C.
/// Nothing in here may grow a virtual function, a `std::string` member or a destructor: the
/// struct is copied byte for byte across a boundary the C++ ABI does not reach.
namespace cabi {

inline constexpr std::uint32_t kAbiMajor = 2;

struct PluginApi {
    std::uint32_t struct_size;  ///< sizeof(PluginApi) in the *producer's* build: read this first
    std::uint32_t abi_major;    ///< must equal kAbiMajor

    // --- mandatory from ABI 1: a stateless transform ---
    const char* name;
    int (*run)(void* handle, const char* in, char* out, std::size_t out_size);

    // --- added in ABI 2, and added *together*: whoever allocates must be the one that frees ---
    void* (*create)();
    void (*destroy)(void* handle);
};

static_assert(std::is_standard_layout_v<PluginApi>,
              "offsetof and a shared C layout both require standard layout");
static_assert(std::is_trivially_copyable_v<PluginApi>,
              "the host copies this struct into its own storage before reading it");

inline constexpr std::size_t kMinStructSize = 2 * sizeof(std::uint32_t);  ///< size + major
inline constexpr std::size_t kRequiredBytes = offsetof(PluginApi, create);  ///< through `run`

enum class Support {
    accepted,  ///< every field this host knows about is present
    partial,   ///< usable, but only the ABI-1 capabilities
    rejected   ///< not usable at all
};

[[nodiscard]] const char* to_string(Support support) noexcept {
    switch (support) {
        case Support::accepted: return "accepted";
        case Support::partial: return "partial";
        case Support::rejected: return "rejected";
    }
    return "?";
}

/// The verdict plus the host's own copy of the descriptor. The copy is the point: after `load()`
/// nothing in this object points at plugin memory, and every field past the producer's
/// `struct_size` is zero rather than uninitialised.
struct Loaded {
    PluginApi api{};
    Support support{Support::rejected};
    std::string reason;    ///< filled in even when accepted, so the demo can print the rule
    bool stateful{false};  ///< both create() and destroy() were present

    [[nodiscard]] bool usable() const noexcept { return support != Support::rejected; }
};

/// Validates a descriptor handed over by a plugin.
///
/// The ABI makes exactly one promise before anything has been checked: the first four bytes are
/// `struct_size`. This function reads those four bytes, copies at most `min(struct_size, sizeof
/// PluginApi)` bytes into a zeroed `PluginApi`, and then validates *the copy*. Reading `create`
/// from a shorter struct would be reading memory that was never written, so the copy is what makes
/// `partial` a safe answer instead of a guess.
[[nodiscard]] inline Loaded load(const void* raw) {
    std::uint32_t struct_size = 0;
    std::memcpy(&struct_size, raw, sizeof struct_size);

    Loaded loaded;
    const std::size_t copied = struct_size < sizeof(PluginApi) ? struct_size : sizeof(PluginApi);
    std::memcpy(&loaded.api, raw, copied);

    if (struct_size < kMinStructSize) {
        loaded.reason = "truncated: no room for abi_major";
        return loaded;
    }
    if (loaded.api.abi_major != kAbiMajor) {
        loaded.reason = "abi_major " + std::to_string(loaded.api.abi_major) + ", host speaks " +
                        std::to_string(kAbiMajor);
        return loaded;
    }
    if (struct_size < kRequiredBytes) {
        loaded.reason = "truncated: no run()";
        return loaded;
    }
    if (loaded.api.name == nullptr || loaded.api.run == nullptr) {
        loaded.reason = "null name or run()";
        return loaded;
    }

    loaded.stateful = struct_size >= sizeof(PluginApi) && loaded.api.create != nullptr &&
                      loaded.api.destroy != nullptr;
    loaded.support = loaded.stateful ? Support::accepted : Support::partial;
    loaded.reason = loaded.stateful ? "full ABI 2" : "ABI 1 prefix: stateless only";
    return loaded;
}

/// Runs one call through an accepted descriptor. Returns the plugin's byte count, or -1 on failure.
///
/// `std::string` appears here and nowhere near the boundary: the C side takes `const char*`, and a
/// `string_view` is *not* NUL-terminated, so the copy is load-bearing rather than decorative.
/// `create`/`destroy` are called only when the descriptor advertised both -- the host never invents
/// a handle for a plugin with no create slot, and never frees plugin memory itself.
[[nodiscard]] inline int invoke(const Loaded& loaded, std::string_view input, std::string& out) {
    if (!loaded.usable() || loaded.api.run == nullptr) return -1;
    char buffer[128] = {};
    const std::string terminated(input);  // string_view -> NUL-terminated, for the C side
    void* handle = loaded.stateful ? loaded.api.create() : nullptr;
    const int written = loaded.api.run(handle, terminated.c_str(), buffer, sizeof buffer);
    if (loaded.stateful) loaded.api.destroy(handle);
    if (written < 0) return -1;
    out.assign(buffer, static_cast<std::size_t>(written));
    return written;
}

}  // namespace cabi

}  // namespace ladder

// ---
// Test material: concrete plugins, factories, observers and C-shaped descriptors. None of it is
// part of the interface; it exists so the rules above can be pinned with numbers instead of prose.
// ---

namespace {

using ladder::LoadStatus;
using ladder::ObjectCounter;
using ladder::Order;
using ladder::Pipeline;
using ladder::PluginObserver;
using ladder::PluginRegistry;
using ladder::SemVer;
namespace abi = ladder::cabi;

int failures = 0;

void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

/// Upper-cases, and counts itself through the CRTP mixin: "the instance was destroyed" becomes an
/// assertion instead of a hope about the allocator.
class UpperPlugin final : public ladder::IPlugin, public ObjectCounter<UpperPlugin> {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "upper"; }
    [[nodiscard]] SemVer version() const noexcept override { return {2, 1}; }

    int run(std::string_view input, std::string& out) override {
        out.assign(input);
        for (char& c : out) c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
        return static_cast<int>(out.size());
    }
};

/// Counts comma-separated fields and refuses empty input, so the pipeline has something to skip.
class CsvPlugin final : public ladder::IPlugin, public ObjectCounter<CsvPlugin> {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "csv"; }
    [[nodiscard]] SemVer version() const noexcept override { return {1, 4}; }

    int run(std::string_view input, std::string& out) override {
        if (input.empty()) return -1;
        std::size_t fields = 1;
        for (char c : input) {
            if (c == ',') ++fields;
        }
        out = std::to_string(fields);
        return static_cast<int>(out.size());
    }
};

class UpperFactory final : public ladder::IPluginFactory {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "upper"; }
    [[nodiscard]] SemVer version() const noexcept override { return {2, 1}; }
    [[nodiscard]] SemVer minimum_host() const noexcept override { return {2, 0}; }
    [[nodiscard]] std::unique_ptr<ladder::IPlugin> make() const override {
        return std::make_unique<UpperPlugin>();
    }
};

class CsvFactory final : public ladder::IPluginFactory {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "csv"; }
    [[nodiscard]] SemVer version() const noexcept override { return {1, 4}; }
    [[nodiscard]] SemVer minimum_host() const noexcept override { return {2, 0}; }
    [[nodiscard]] std::unique_ptr<ladder::IPlugin> make() const override {
        return std::make_unique<CsvPlugin>();
    }
};

/// Needs a 3.x host: `add()` must refuse it, and it must never be constructed to find that out.
class FutureFactory final : public ladder::IPluginFactory {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "future"; }
    [[nodiscard]] SemVer version() const noexcept override { return {3, 0}; }
    [[nodiscard]] SemVer minimum_host() const noexcept override { return {3, 0}; }
    [[nodiscard]] std::unique_ptr<ladder::IPlugin> make() const override { return nullptr; }
};

/// A registered plugin whose factory declines: `create()` has to answer nullptr, not throw.
class DecliningFactory final : public ladder::IPluginFactory {
public:
    [[nodiscard]] std::string_view name() const noexcept override { return "declining"; }
    [[nodiscard]] SemVer version() const noexcept override { return {1, 0}; }
    [[nodiscard]] SemVer minimum_host() const noexcept override { return {2, 0}; }
    [[nodiscard]] std::unique_ptr<ladder::IPlugin> make() const override { return nullptr; }
};

/// Records notifications, counts itself, and can run one extra action from inside a callback --
/// which is how a test drops a sibling observer mid-notification.
class RecordingObserver final : public PluginObserver, public ObjectCounter<RecordingObserver> {
public:
    std::vector<std::string> loaded;
    std::vector<std::string> unloaded;
    std::function<void()> on_load;

    void on_plugin_loaded(std::string_view name) override {
        loaded.emplace_back(name);
        if (on_load) on_load();
    }

    void on_plugin_unloaded(std::string_view name) override { unloaded.emplace_back(name); }
};

// ---
// The C side of the ABI, written the way a plugin would: plain functions, a plain struct, and a
// private state type the host never sees.
// ---

int abi_created = 0;
int abi_destroyed = 0;

struct AbiState {
    unsigned calls{0};
};

void* abi_create() {
    ++abi_created;
    return new AbiState{};
}

void abi_destroy(void* handle) {
    ++abi_destroyed;
    delete static_cast<AbiState*>(handle);
}

/// Copies `in` upper-cased into `out`, always NUL-terminating, never writing past `out_size`.
int copy_upper(const char* in, char* out, std::size_t out_size) {
    if (out_size == 0) return -1;
    std::size_t i = 0;
    for (; in[i] != '\0' && i + 1 < out_size; ++i) {
        out[i] = static_cast<char>(std::toupper(static_cast<unsigned char>(in[i])));
    }
    out[i] = '\0';
    return static_cast<int>(i);
}

/// Stateless run, the ABI-1 capability.
int abi_run_plain(void* /*handle*/, const char* in, char* out, std::size_t out_size) {
    return copy_upper(in, out, out_size);
}

/// Stateful run, the ABI-2 capability: appends the call number kept in the plugin's own state.
int abi_run_counted(void* handle, const char* in, char* out, std::size_t out_size) {
    auto* state = static_cast<AbiState*>(handle);
    if (state == nullptr) return copy_upper(in, out, out_size);
    const int written = copy_upper(in, out, out_size);
    if (written < 0) return -1;
    const auto used = static_cast<std::size_t>(written);
    if (used + 4 < out_size) {
        std::snprintf(out + used, out_size - used, " [%u]", ++state->calls);
        return static_cast<int>(std::strlen(out));
    }
    ++state->calls;
    return written;
}

/// Always fails, so `invoke` has a negative path to report.
int abi_run_fails(void* /*handle*/, const char* /*in*/, char* /*out*/, std::size_t /*out_size*/) {
    return -1;
}

/// An ABI-1-shaped descriptor: the layout a plugin built before `create`/`destroy` existed has.
struct ApiPrefix {
    std::uint32_t struct_size;
    std::uint32_t abi_major;
    const char* name;
    int (*run)(void* handle, const char* in, char* out, std::size_t out_size);
};

/// A descriptor from a future host: everything this host knows, plus one field it does not.
struct ApiFuture {
    std::uint32_t struct_size;
    std::uint32_t abi_major;
    const char* name;
    int (*run)(void*, const char*, char*, std::size_t);
    void* (*create)();
    void (*destroy)(void*);
    const char* metadata;  ///< ABI 3, unknown here
};

/// Nothing but the bootstrap field: the shape a wrong pointer or a half-written struct has.
struct ApiOnlySize {
    std::uint32_t struct_size;
};

/// Long enough for `abi_major`, too short for `run()`.
struct ApiHalf {
    std::uint32_t struct_size;
    std::uint32_t abi_major;
};

using AbiRun = int (*)(void*, const char*, char*, std::size_t);

abi::PluginApi full_descriptor(AbiRun run = &abi_run_counted) {
    return abi::PluginApi{static_cast<std::uint32_t>(sizeof(abi::PluginApi)), abi::kAbiMajor,
                          "upper", run, &abi_create, &abi_destroy};
}

ApiPrefix prefix_descriptor() {
    return ApiPrefix{static_cast<std::uint32_t>(sizeof(ApiPrefix)), abi::kAbiMajor, "upper-v1",
                     &abi_run_plain};
}

ApiFuture future_descriptor() {
    return ApiFuture{static_cast<std::uint32_t>(sizeof(ApiFuture)), abi::kAbiMajor, "upper-future",
                     &abi_run_counted, &abi_create, &abi_destroy, "abi3-extra"};
}

// ---------------------------------------------------------------------------
// Registry: ordering, duplicates, the version gate, and ownership.
// ---------------------------------------------------------------------------

std::vector<std::string> names_of(const PluginRegistry& registry) {
    std::vector<std::string> names;
    for (const PluginRegistry::Info& info : registry.catalogue()) names.push_back(info.name);
    return names;
}

void test_catalogue_is_sorted_by_name() {
    PluginRegistry registry({2, 2});
    check_eq(registry.size(), std::size_t{0}, "a fresh registry is empty");

    check_eq(registry.add(std::make_unique<CsvFactory>(), 1), LoadStatus::ok, "csv registers");
    check_eq(registry.add(std::make_unique<UpperFactory>(), 5), LoadStatus::ok, "upper registers");
    check_eq(names_of(registry), std::vector<std::string>({"csv", "upper"}),
             "the catalogue is sorted by name, not by insertion order");
    check(registry.contains("upper"), "contains() finds a registered plugin");
    check(!registry.contains("marklar"), "and rejects a name that is not there");
}

void test_duplicate_registration_is_refused() {
    PluginRegistry registry({2, 2});
    check_eq(registry.add(std::make_unique<UpperFactory>()), LoadStatus::ok, "the first one wins");
    check_eq(registry.add(std::make_unique<UpperFactory>()), LoadStatus::duplicate,
             "a second factory under the same name is refused");
    check_eq(registry.size(), std::size_t{1}, "and the catalogue did not grow");
}

void test_invalid_factories_are_refused() {
    PluginRegistry registry({2, 2});
    check_eq(registry.add(nullptr), LoadStatus::invalid, "a null factory is refused");

    struct Nameless final : ladder::IPluginFactory {
        [[nodiscard]] std::string_view name() const noexcept override { return {}; }
        [[nodiscard]] SemVer version() const noexcept override { return {1, 0}; }
        [[nodiscard]] SemVer minimum_host() const noexcept override { return {2, 0}; }
        [[nodiscard]] std::unique_ptr<ladder::IPlugin> make() const override { return nullptr; }
    };
    check_eq(registry.add(std::make_unique<Nameless>()), LoadStatus::invalid,
             "a factory with no name is refused: it could never be looked up");
    check_eq(registry.size(), std::size_t{0}, "nothing was stored");
}

void test_version_gate_runs_at_registration() {
    // A 2.2 host: the plugin that wants 3.0 never enters the catalogue.
    PluginRegistry host_22({2, 2});
    check_eq(host_22.add(std::make_unique<FutureFactory>()), LoadStatus::incompatible,
             "a plugin needing 3.0 is refused by a 2.2 host");
    check_eq(host_22.size(), std::size_t{0}, "refused before it was stored, not at first use");
    check(!host_22.contains("future"), "so it is not in the catalogue either");

    PluginRegistry host_30({3, 1});
    check_eq(host_30.add(std::make_unique<FutureFactory>()), LoadStatus::ok,
             "the same plugin registers on a 3.1 host");

    check(ladder::satisfies({2, 9}, {2, 1}), "same major, newer minor: satisfied");
    check(!ladder::satisfies({2, 0}, {2, 1}), "same major, older minor: refused");
    check(!ladder::satisfies({3, 0}, {2, 9}),
          "a newer major is not 'greater or equal' -- it is a different contract");
}

void test_created_instances_are_owned() {
    UpperPlugin::reset();
    {
        PluginRegistry registry({2, 2});
        registry.add(std::make_unique<UpperFactory>());

        const std::unique_ptr<ladder::IPlugin> plugin = registry.create("upper");
        check(plugin != nullptr, "create() returns an instance");
        check_eq(UpperPlugin::live(), std::size_t{1}, "exactly one instance is alive");
        check_eq(plugin->version(), (SemVer{2, 1}), "the instance reports the factory's version");

        std::string out;
        check_eq(plugin->run("abc", out), 3, "run reports the byte count");
        check_eq(out, std::string("ABC"), "and upper-cased the input");

        const std::unique_ptr<ladder::IPlugin> second = registry.create("upper");
        check_eq(UpperPlugin::live(), std::size_t{2}, "every create() is a fresh instance");
        check_eq(UpperPlugin::made(), std::size_t{2}, "and the factory was asked twice");
        check_eq(second->run("", out), 0, "an empty input yields an empty output, not a failure");
    }  // the registry and both unique_ptrs die here
    check_eq(UpperPlugin::live(), std::size_t{0},
             "out of scope: the unique_ptrs destroyed both instances");
}

void test_create_reports_absence_instead_of_throwing() {
    PluginRegistry registry({2, 2});
    registry.add(std::make_unique<DecliningFactory>());

    check(registry.create("marklar") == nullptr, "an unregistered name yields nullptr");
    check(registry.create("declining") == nullptr, "and a declining factory yields nullptr too");
    check_eq(registry.size(), std::size_t{1},
             "the entry stays registered: 'declined now' is not 'unregistered'");
}

void test_remove_updates_the_catalogue() {
    PluginRegistry registry({2, 2});
    registry.add(std::make_unique<UpperFactory>());
    registry.add(std::make_unique<CsvFactory>());

    check(registry.remove("upper"), "removing a registered plugin succeeds");
    check(!registry.remove("upper"), "removing it twice does not");
    check(!registry.contains("upper"), "and it is gone from the catalogue");
    check_eq(names_of(registry), std::vector<std::string>({"csv"}), "one entry left");
}

// ---------------------------------------------------------------------------
// Observers: weak references, expiry, and callbacks that mutate the subscriber list.
// ---------------------------------------------------------------------------

void test_weak_observers_unsubscribe_by_dying() {
    RecordingObserver::reset();
    PluginRegistry registry({2, 2});
    auto keeper = std::make_shared<RecordingObserver>();
    registry.subscribe(keeper);

    {
        auto shortlived = std::make_shared<RecordingObserver>();
        registry.subscribe(shortlived);
        check_eq(registry.subscribers(), std::size_t{2}, "two live observers");

        check_eq(registry.add(std::make_unique<UpperFactory>()), LoadStatus::ok, "upper loads");
        check_eq(shortlived->loaded.size(), std::size_t{1}, "the doomed observer heard it too");
    }  // the last external shared_ptr to the second observer goes away here

    check_eq(RecordingObserver::live(), std::size_t{1}, "only the keeper is still constructed");
    check_eq(registry.subscribers(), std::size_t{1},
             "asking pruned the expired one: no unsubscribe call was needed");
    check_eq(keeper->loaded.size(), std::size_t{1}, "the keeper's record is untouched");

    registry.add(std::make_unique<CsvFactory>());
    check_eq(keeper->loaded.size(), std::size_t{2}, "and it hears about the next load");
}

void test_observer_dropped_mid_notification() {
    RecordingObserver::reset();
    PluginRegistry registry({2, 2});
    auto watcher = std::make_shared<RecordingObserver>();
    auto doomed = std::make_shared<RecordingObserver>();
    const std::weak_ptr<RecordingObserver> tracker = doomed;

    registry.subscribe(watcher);
    registry.subscribe(doomed);
    // `watcher` is notified first and releases the only external reference to `doomed`.
    watcher->on_load = [&doomed] { doomed.reset(); };

    check_eq(registry.add(std::make_unique<UpperFactory>()), LoadStatus::ok, "upper loads");

    check(doomed == nullptr, "the callback released its reference");
    check(tracker.expired(), "the sibling died when the notification round ended");
    check_eq(RecordingObserver::live(), std::size_t{1}, "only the watcher is alive");
    check_eq(registry.subscribers(), std::size_t{1}, "and the registry pruned the dead one");

    registry.add(std::make_unique<CsvFactory>());
    check_eq(watcher->loaded.size(), std::size_t{2},
             "the next round reaches the survivor only -- the list was never invalidated");
}

void test_subscribing_from_inside_a_callback_is_safe() {
    RecordingObserver::reset();
    PluginRegistry registry({2, 2});
    auto first = std::make_shared<RecordingObserver>();
    auto late = std::make_shared<RecordingObserver>();
    registry.subscribe(first);
    // The callback grows the subscriber list while the registry is notifying it.
    first->on_load = [&registry, &late] { registry.subscribe(late); };

    check_eq(registry.add(std::make_unique<UpperFactory>()), LoadStatus::ok, "upper loads");
    check_eq(first->loaded.size(), std::size_t{1}, "the first observer heard it once");
    check_eq(late->loaded.size(), std::size_t{0},
             "the observer that joined mid-round is not called for that same round");
    check_eq(registry.subscribers(), std::size_t{2}, "but it is subscribed from the next round on");

    registry.add(std::make_unique<CsvFactory>());
    check_eq(late->loaded.size(), std::size_t{1}, "and it hears the next load");
    check_eq(first->loaded.size(), std::size_t{2}, "as does the first one");
}

void test_unload_from_inside_a_callback_is_safe() {
    PluginRegistry registry({2, 2});
    auto watcher = std::make_shared<RecordingObserver>();
    registry.subscribe(watcher);
    registry.add(std::make_unique<UpperFactory>());

    // Re-entrancy: a load callback removes a *different* plugin, which notifies again.
    watcher->on_load = [&registry] { (void)registry.remove("upper"); };
    registry.add(std::make_unique<CsvFactory>());

    check(!registry.contains("upper"), "the plugin was removed from inside the callback");
    check_eq(watcher->unloaded.size(), std::size_t{1}, "and the unload was announced");
    check_eq(watcher->loaded.size(), std::size_t{2}, "both loads were announced");
    check_eq(names_of(registry), std::vector<std::string>({"csv"}), "only csv survives");
}

// ---------------------------------------------------------------------------
// Pipeline: the comparator is a runtime choice, and a failing plugin is skipped.
// ---------------------------------------------------------------------------

void test_pipeline_order_is_a_runtime_choice() {
    PluginRegistry registry({2, 2});
    registry.add(std::make_unique<CsvFactory>(), 1);    // lower priority
    registry.add(std::make_unique<UpperFactory>(), 5);  // higher priority

    const Pipeline by_name(registry, Order::by_name);
    const Pipeline by_priority(registry, Order::by_priority);

    check_eq(by_name.plan(), std::vector<std::string>({"csv", "upper"}),
             "by_name ignores the priorities");
    check_eq(by_priority.plan(), std::vector<std::string>({"upper", "csv"}),
             "by_priority puts the higher number first");

    std::vector<std::pair<std::string, std::string>> results;
    check_eq(by_priority.run_all("a,b,c", results), std::size_t{2}, "both plugins ran");
    check_eq(results.size(), std::size_t{2}, "and both produced output");
    check_eq(results.at(0).first, std::string("upper"), "upper ran first under by_priority");
    check_eq(results.at(0).second, std::string("A,B,C"), "upper-cased the whole line");
    check_eq(results.at(1).first, std::string("csv"), "csv ran second");
    check_eq(results.at(1).second, std::string("3"), "and counted three fields");
}

void test_pipeline_skips_failures() {
    PluginRegistry registry({2, 2});
    registry.add(std::make_unique<UpperFactory>(), 5);
    registry.add(std::make_unique<CsvFactory>(), 1);
    registry.add(std::make_unique<DecliningFactory>(), 9);  // first by priority, but cannot run

    const Pipeline pipeline(registry, Order::by_priority);
    std::vector<std::pair<std::string, std::string>> results;
    check_eq(pipeline.run_all("", results), std::size_t{1},
             "an empty line: csv refuses, the declining factory has nothing, upper still runs");
    check_eq(results.size(), std::size_t{1}, "only one result");
    check_eq(results.at(0).first, std::string("upper"), "and it is upper");
    check_eq(results.at(0).second, std::string(""), "with an empty output, not an error");
}

// ---------------------------------------------------------------------------
// The C ABI: what the host accepts, what it only half-accepts, and what it refuses.
// ---------------------------------------------------------------------------

void test_abi_full_descriptor_is_accepted() {
    const abi::PluginApi api = full_descriptor();
    const abi::Loaded loaded = abi::load(&api);

    check_eq(loaded.support, abi::Support::accepted, "a complete ABI-2 struct is accepted");
    check(loaded.stateful, "create and destroy are both present, so the plugin is stateful");
    check_eq(loaded.reason, std::string("full ABI 2"), "for the reason the demo will print");
    check_eq(loaded.api.struct_size, static_cast<std::uint32_t>(sizeof(abi::PluginApi)),
             "the host's copy carries the producer's own size");

    abi_created = 0;
    abi_destroyed = 0;
    std::string out;
    check_eq(abi::invoke(loaded, "abc", out), 7, "run returns the byte count, the number included");
    check_eq(out, std::string("ABC [1]"), "and the plugin's own state numbered the call");
    check_eq(abi_created, 1, "the host called create() exactly once");
    check_eq(abi_destroyed, 1, "and destroy() exactly once: whoever allocates frees");

    // One handle per call: `invoke` brackets create/destroy around a single run, so the plugin's
    // counter starts again instead of leaking state from the previous call. A host that wants the
    // number to advance has to keep the handle alive between calls -- the plugin offers the slot,
    // the caller decides the lifetime.
    check_eq(abi::invoke(loaded, "abc", out), 7, "a second call goes through the same route");
    check_eq(out, std::string("ABC [1]"), "with a brand-new handle, so the counter restarts");
    check_eq(abi_created, 2, "create() again");
    check_eq(abi_destroyed, 2, "and destroy() again");
}

void test_abi_prefix_descriptor_is_partial() {
    const ApiPrefix prefix = prefix_descriptor();
    const abi::Loaded loaded = abi::load(&prefix);

    check_eq(prefix.struct_size, static_cast<std::uint32_t>(abi::kRequiredBytes),
             "an ABI-1 plugin's struct_size is exactly the mandatory prefix");
    check_eq(loaded.support, abi::Support::partial, "so the host can use it, but only partly");
    check(!loaded.stateful, "there is no create/destroy to call");
    check_eq(loaded.reason, std::string("ABI 1 prefix: stateless only"), "and it says why");
    check_eq(std::string(loaded.api.name), std::string("upper-v1"),
             "the fields inside struct_size survived the copy");
    check(loaded.api.create == nullptr && loaded.api.destroy == nullptr,
          "the fields past struct_size are zero in the host's copy, never read from the plugin");

    abi_created = 0;
    abi_destroyed = 0;
    std::string out;
    check_eq(abi::invoke(loaded, "abc", out), 3, "a stateless plugin still runs");
    check_eq(out, std::string("ABC"), "with the plain run slot");
    check_eq(abi_created, 0, "and the host never invents a handle for it");
    check_eq(abi_destroyed, 0, "nor frees one");
}

void test_abi_truncated_and_wrong_major_are_rejected() {
    const ApiOnlySize only_size{sizeof(std::uint32_t)};
    const abi::Loaded no_major = abi::load(&only_size);
    check_eq(no_major.support, abi::Support::rejected, "four bytes cannot even hold abi_major");
    check_eq(no_major.reason, std::string("truncated: no room for abi_major"), "and says so");

    const ApiHalf half{static_cast<std::uint32_t>(sizeof(ApiHalf)), abi::kAbiMajor};
    const abi::Loaded no_run = abi::load(&half);
    check_eq(no_run.support, abi::Support::rejected, "eight bytes cannot reach run()");
    check_eq(no_run.reason, std::string("truncated: no run()"), "and says so");

    abi::PluginApi wrong_major = full_descriptor();
    wrong_major.abi_major = 1;
    const abi::Loaded mismatched = abi::load(&wrong_major);
    check_eq(mismatched.support, abi::Support::rejected,
             "a different major is refused before any other field matters");
    check_eq(mismatched.reason, std::string("abi_major 1, host speaks 2"), "naming both numbers");

    const abi::PluginApi no_run_slot = full_descriptor(nullptr);
    check_eq(abi::load(&no_run_slot).support, abi::Support::rejected,
             "a full-size struct with a null run() is still refused");

    std::string out;
    check_eq(abi::invoke(no_run, "abc", out), -1, "and a rejected descriptor cannot be run");
    check_eq(abi::invoke(mismatched, "abc", out), -1, "not even by accident");
}

void test_abi_future_descriptor_is_forward_compatible() {
    const ApiFuture future = future_descriptor();
    check(future.struct_size > sizeof(abi::PluginApi),
          "the fixture really is bigger than this host's struct");

    const abi::Loaded loaded = abi::load(&future);
    check_eq(loaded.support, abi::Support::accepted,
             "a bigger struct of the same major is accepted: additions are why struct_size exists");
    check_eq(loaded.reason, std::string("full ABI 2"), "the host still speaks its own ABI");
    check_eq(loaded.api.struct_size, static_cast<std::uint32_t>(sizeof(ApiFuture)),
             "and it remembers which size the producer claimed");

    std::string out;
    check_eq(abi::invoke(loaded, "abc", out), 7, "the known fields work");
    check_eq(out, std::string("ABC [1]"), "the unknown `metadata` field was simply not read");
}

void test_abi_invoke_reports_plugin_failure() {
    const abi::PluginApi api = full_descriptor(&abi_run_fails);
    const abi::Loaded loaded = abi::load(&api);
    check(loaded.usable(), "the descriptor itself is fine");

    std::string out = "untouched";
    check_eq(abi::invoke(loaded, "abc", out), -1, "a negative return is passed through");
    check_eq(out, std::string("untouched"), "and the caller's string is not half-written");
}

int run_tests() {
    failures = 0;
    test_catalogue_is_sorted_by_name();
    test_duplicate_registration_is_refused();
    test_invalid_factories_are_refused();
    test_version_gate_runs_at_registration();
    test_created_instances_are_owned();
    test_create_reports_absence_instead_of_throwing();
    test_remove_updates_the_catalogue();
    test_weak_observers_unsubscribe_by_dying();
    test_observer_dropped_mid_notification();
    test_subscribing_from_inside_a_callback_is_safe();
    test_unload_from_inside_a_callback_is_safe();
    test_pipeline_order_is_a_runtime_choice();
    test_pipeline_skips_failures();
    test_abi_full_descriptor_is_accepted();
    test_abi_prefix_descriptor_is_partial();
    test_abi_truncated_and_wrong_major_are_rejected();
    test_abi_future_descriptor_is_forward_compatible();
    test_abi_invoke_reports_plugin_failure();
    return failures == 0 ? 0 : 1;
}

// ---------------------------------------------------------------------------
// The demo: the same numbers the tests assert, printed instead of asserted.
// ---------------------------------------------------------------------------

void print_catalogue(const PluginRegistry& registry) {
    std::printf("  %-10s %-6s %s\n", "name", "ver", "priority");
    for (const PluginRegistry::Info& info : registry.catalogue()) {
        std::printf("  %-10s %u.%-4u %d\n", info.name.c_str(),
                    static_cast<unsigned>(info.version.major),
                    static_cast<unsigned>(info.version.minor), info.priority);
    }
}

void print_plan(const char* label, const Pipeline& pipeline) {
    std::printf("  %-14s", label);
    for (const std::string& name : pipeline.plan()) std::printf(" %s", name.c_str());
    std::printf("\n");
}

void print_abi_row(const char* label, const void* descriptor) {
    const abi::Loaded loaded = abi::load(descriptor);
    std::printf("  %-12s %-9s %-34s", label, abi::to_string(loaded.support),
                loaded.reason.c_str());
    if (!loaded.usable()) {
        std::printf(" run: refused\n");
        return;
    }
    std::string out;
    const int written = abi::invoke(loaded, "hello plugin", out);
    std::printf(" run: %d -> \"%s\"\n", written, out.c_str());
}
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();
    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    UpperPlugin::reset();
    CsvPlugin::reset();

    std::printf("registry: a host that speaks plugin API 2.2\n\n");
    {
        PluginRegistry registry({2, 2});

        // Subscribed before anything is registered, so the observers have something to observe.
        auto keeper = std::make_shared<RecordingObserver>();
        registry.subscribe(keeper);
        auto temporary = std::make_shared<RecordingObserver>();
        registry.subscribe(temporary);

        std::printf("-- registration, with two observers listening --\n");
        std::printf("  csv  (needs 2.0) : %s\n",
                    ladder::to_string(registry.add(std::make_unique<CsvFactory>(), 1)));
        std::printf("  upper(needs 2.0) : %s\n",
                    ladder::to_string(registry.add(std::make_unique<UpperFactory>(), 5)));
        std::printf("  upper again      : %s\n",
                    ladder::to_string(registry.add(std::make_unique<UpperFactory>(), 5)));
        std::printf("  future(needs 3.0): %s\n",
                    ladder::to_string(registry.add(std::make_unique<FutureFactory>(), 9)));

        std::printf("\n-- catalogue (sorted by name, whatever the registration order) --\n");
        print_catalogue(registry);

        std::printf("\n-- load order, decided at runtime --\n");
        print_plan("by_name:", Pipeline(registry, Order::by_name));
        print_plan("by_priority:", Pipeline(registry, Order::by_priority));

        std::printf("\n-- pipeline over \"a,b,c\" --\n");
        std::vector<std::pair<std::string, std::string>> results;
        const Pipeline pipeline(registry, Order::by_priority);
        const std::size_t ran = pipeline.run_all("a,b,c", results);
        for (const std::pair<std::string, std::string>& result : results) {
            std::printf("  %-6s -> %s\n", result.first.c_str(), result.second.c_str());
        }
        std::printf("  %zu plugin(s) produced output; every instance is already gone (live=%zu)\n",
                    ran, UpperPlugin::live() + CsvPlugin::live());

        std::printf("\n-- observers, held weakly --\n");
        std::printf("  the keeper saw %zu load(s) and %zu unload(s)\n", keeper->loaded.size(),
                    keeper->unloaded.size());
        std::printf("  subscribers, both alive     : %zu\n", registry.subscribers());
        temporary.reset();  // no unsubscribe call: the object simply stops existing
        std::printf("  subscribers, one went away  : %zu (pruned on the next notification)\n",
                    registry.subscribers());
        registry.remove("csv");
        std::printf("  the keeper saw %zu unload(s) after removing csv\n", keeper->unloaded.size());
    }

    std::printf("\n-- ownership proof: everything above is out of scope --\n");
    std::printf("  live instances: upper=%zu made=%zu, csv=%zu made=%zu\n", UpperPlugin::live(),
                UpperPlugin::made(), CsvPlugin::live(), CsvPlugin::made());

    std::printf("\n-- C ABI: one host, five descriptors --\n");
    std::printf("  sizeof(struct)=%zu, mandatory prefix=%zu, host abi_major=%u\n",
                sizeof(abi::PluginApi), abi::kRequiredBytes,
                static_cast<unsigned>(abi::kAbiMajor));

    const abi::PluginApi full = full_descriptor();
    const ApiPrefix prefix = prefix_descriptor();
    const ApiFuture future = future_descriptor();
    abi::PluginApi wrong_major = full_descriptor();
    wrong_major.abi_major = 1;
    const ApiHalf half{static_cast<std::uint32_t>(sizeof(ApiHalf)), abi::kAbiMajor};

    print_abi_row("abi2 full", &full);
    print_abi_row("abi1 prefix", &prefix);
    print_abi_row("abi3 future", &future);
    print_abi_row("abi1 major", &wrong_major);
    print_abi_row("8 bytes", &half);

    std::printf("\nstatus: %s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
    return status;
}
