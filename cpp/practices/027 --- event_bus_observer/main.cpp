/// @file
/// An event bus whose observers are held *weakly*: the bus never keeps a subscriber alive.
///
/// `examples/observer.cpp` holds `std::shared_ptr<Observer>` in the subject, which is the cycle D08
/// asks you to break; `examples/event_dispatcher.cpp` keeps plain `std::function`s, which can never
/// expire at all. This item takes the third position, the one that works in a long-lived service: the
/// bus stores a strong *handler* and a weak *owner token*, and a subscriber that goes away is dropped
/// on the next publish without anybody calling `unsubscribe`.
///
/// * **Two pointers, two jobs.** The `std::function` is owned by the bus (otherwise a temporary
///   lambda would expire immediately); the `std::weak_ptr<const void>` is owned by the subscriber and
///   decides *whether* the handler still matters. Neither alone gives you both lifetimes.
/// * **The registry is type-erased, the calls are not.** `subscribe<Event>` / `publish<Event>` are
///   fully typed at the call site; the bus only holds a `detail::ChannelBase*` looked up by
///   `typeid(Event)`, and the `void*` never escapes the one place that casts it back.
/// * **`publish` releases the lock before invoking.** An observer that subscribes, unsubscribes, or
///   publishes from inside a handler is then simply correct instead of a deadlock. The price is
///   documented and tested: an observer removed mid-dispatch may still run in that dispatch.
/// * **RAII unsubscription.** `subscribe` returns a move-only `Subscription`; letting it go
///   disconnects. This is the half of the Observer pattern that tutorial versions always omit and
///   that every real codebase ends up adding.
/// * **A throwing observer is not swallowed.** The exception reaches the publisher, later observers
///   in that publish are skipped, and the bus remains consistent because the lock was already
///   released -- a policy stated here rather than discovered in production.

#include <algorithm>
#include <atomic>
#include <cstdio>
#include <functional>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <thread>
#include <typeindex>
#include <typeinfo>
#include <type_traits>
#include <unordered_map>
#include <utility>
#include <vector>

namespace ladder {

class EventBus;

/// Move-only RAII handle: dropping it disconnects the observer.
class Subscription {
public:
    Subscription() noexcept = default;
    Subscription(const Subscription&) = delete;
    Subscription& operator=(const Subscription&) = delete;

    Subscription(Subscription&& other) noexcept
        : bus_(other.bus_), type_(other.type_), id_(other.id_) {
        other.bus_ = nullptr;
        other.id_ = 0;
    }

    Subscription& operator=(Subscription&& other) noexcept {
        if (this != &other) {
            disconnect();
            bus_ = other.bus_;
            type_ = other.type_;
            id_ = other.id_;
            other.bus_ = nullptr;
            other.id_ = 0;
        }
        return *this;
    }

    ~Subscription() { disconnect(); }

    void disconnect();
    [[nodiscard]] bool connected() const noexcept { return bus_ != nullptr; }

private:
    friend class EventBus;
    Subscription(EventBus* bus, const std::type_info* type, std::size_t id) noexcept
        : bus_(bus), type_(type), id_(id) {}

    EventBus* bus_ = nullptr;
    const std::type_info* type_ = nullptr;  // type_info objects are static: a pointer is a stable key
    std::size_t id_ = 0;
};

namespace detail {

class ChannelBase {
public:
    ChannelBase() = default;
    ChannelBase(const ChannelBase&) = delete;
    ChannelBase& operator=(const ChannelBase&) = delete;
    virtual ~ChannelBase() = default;

    /// `event` must point at an object of the channel's own type; only `EventBus` calls this.
    virtual std::size_t deliver(const void* event) = 0;
    virtual bool remove(std::size_t id) = 0;
    virtual std::size_t prune() = 0;
    virtual std::size_t size() const = 0;
};

template <class Event>
class Channel final : public ChannelBase {
public:
    using Handler = std::function<void(const Event&)>;

    std::size_t add(std::weak_ptr<const void> owner, Handler handler) {
        const std::lock_guard<std::mutex> lock(mutex_);
        const std::size_t id = next_id_++;
        slots_.push_back(Slot{id, std::move(owner), std::move(handler)});
        return id;
    }

    bool remove(std::size_t id) override {
        const std::lock_guard<std::mutex> lock(mutex_);
        const auto slot =
            std::find_if(slots_.begin(), slots_.end(), [id](const Slot& s) { return s.id == id; });
        if (slot == slots_.end()) return false;
        slots_.erase(slot);
        return true;
    }

    std::size_t deliver(const void* event) override {
        const Event& typed = *static_cast<const Event*>(event);
        std::vector<Handler> live;
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            drop_expired_locked();
            live.reserve(slots_.size());
            for (const Slot& slot : slots_) live.push_back(slot.handler);
        }
        // Everything below runs unlocked: a handler may publish, subscribe, or unsubscribe.
        for (const Handler& handler : live) handler(typed);
        return live.size();
    }

    std::size_t prune() override {
        const std::lock_guard<std::mutex> lock(mutex_);
        return drop_expired_locked();
    }

    std::size_t size() const override {
        const std::lock_guard<std::mutex> lock(mutex_);
        std::size_t live = 0;
        for (const Slot& slot : slots_) {
            if (!slot.owner.expired()) ++live;
        }
        return live;
    }

private:
    struct Slot {
        std::size_t id;
        std::weak_ptr<const void> owner;
        Handler handler;
    };

    std::size_t drop_expired_locked() {
        const std::size_t before = slots_.size();
        slots_.erase(std::remove_if(slots_.begin(), slots_.end(),
                                    [](const Slot& slot) { return slot.owner.expired(); }),
                     slots_.end());
        return before - slots_.size();
    }

    mutable std::mutex mutex_;
    std::vector<Slot> slots_;
    std::size_t next_id_ = 1;
};

}  // namespace detail

class EventBus {
public:
    EventBus() = default;
    EventBus(const EventBus&) = delete;
    EventBus& operator=(const EventBus&) = delete;

    /// Subscribes while `owner` is alive. The handler is owned by the bus; the *relevance* of the
    /// handler is owned by the caller, which is the whole point of the weak token.
    template <class Event, class Handler>
    Subscription subscribe(std::shared_ptr<const void> owner, Handler handler) {
        static_assert(std::is_invocable_v<Handler&, const Event&>,
                      "an observer must accept (const Event&)");
        detail::Channel<Event>& channel = channel_for<Event>();
        const std::size_t id =
            channel.add(std::move(owner), typename detail::Channel<Event>::Handler(std::move(handler)));
        return Subscription(this, &typeid(Event), id);
    }

    /// Returns how many observers were invoked. Unknown event types cost one map lookup.
    template <class Event>
    std::size_t publish(const Event& event) {
        detail::ChannelBase* channel = find(typeid(Event));
        if (channel == nullptr) return 0;
        return channel->deliver(&event);
    }

    template <class Event>
    std::size_t observer_count() const {
        const detail::ChannelBase* channel = find(typeid(Event));
        return channel == nullptr ? 0 : channel->size();
    }

    template <class Event>
    std::size_t prune_expired() {
        detail::ChannelBase* channel = find_mutable(typeid(Event));
        return channel == nullptr ? 0 : channel->prune();
    }

    [[nodiscard]] std::size_t channel_count() const {
        const std::lock_guard<std::mutex> lock(mutex_);
        return channels_.size();
    }

    [[nodiscard]] std::size_t observer_count() const {
        std::vector<detail::ChannelBase*> all;
        {
            const std::lock_guard<std::mutex> lock(mutex_);
            all.reserve(channels_.size());
            for (const auto& entry : channels_) all.push_back(entry.second.get());
        }
        std::size_t total = 0;
        for (const detail::ChannelBase* channel : all) total += channel->size();
        return total;
    }

private:
    friend class Subscription;

    template <class Event>
    detail::Channel<Event>& channel_for() {
        const std::lock_guard<std::mutex> lock(mutex_);
        std::unique_ptr<detail::ChannelBase>& slot = channels_[std::type_index(typeid(Event))];
        if (!slot) slot = std::make_unique<detail::Channel<Event>>();
        return static_cast<detail::Channel<Event>&>(*slot);
    }

    detail::ChannelBase* find(const std::type_info& type) const {
        const std::lock_guard<std::mutex> lock(mutex_);
        const auto entry = channels_.find(std::type_index(type));
        return entry == channels_.end() ? nullptr : entry->second.get();
    }

    detail::ChannelBase* find_mutable(const std::type_info& type) {
        const std::lock_guard<std::mutex> lock(mutex_);
        const auto entry = channels_.find(std::type_index(type));
        return entry == channels_.end() ? nullptr : entry->second.get();
    }

    void unsubscribe(const std::type_info& type, std::size_t id) {
        detail::ChannelBase* channel = find(type);
        if (channel != nullptr) channel->remove(id);
    }

    mutable std::mutex mutex_;
    std::unordered_map<std::type_index, std::unique_ptr<detail::ChannelBase>> channels_;
};

inline void Subscription::disconnect() {
    if (bus_ == nullptr) return;
    EventBus* bus = bus_;
    bus_ = nullptr;  // idempotent, and re-entrant-safe if a handler drops its own Subscription
    bus->unsubscribe(*type_, id_);
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::EventBus;
using ladder::Subscription;

struct OrderCreated {
    int id = 0;
    int quantity = 0;
};
struct OrderShipped {
    int id = 0;
};
struct Tick {
    int n = 0;
};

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

/// What a subscriber "owns": letting this go is what silently unsubscribes.
std::shared_ptr<const void> make_token() { return std::make_shared<int>(0); }

void test_observers_receive_the_event() {
    EventBus bus;
    const auto token = make_token();
    std::vector<std::string> order;

    Subscription audit = bus.subscribe<OrderCreated>(token, [&order](const OrderCreated& event) {
        order.push_back("audit:" + std::to_string(event.id));
    });
    Subscription warehouse = bus.subscribe<OrderCreated>(token, [&order](const OrderCreated& event) {
        order.push_back("warehouse:" + std::to_string(event.id) + "x" +
                        std::to_string(event.quantity));
    });

    check_eq(bus.observer_count<OrderCreated>(), std::size_t{2}, "two observers are registered");
    check_eq(bus.publish(OrderCreated{7, 3}), std::size_t{2}, "both were invoked");

    check_eq(order.size(), std::size_t{2}, "in subscription order");
    check_eq(order[0], std::string{"audit:7"}, "audit first");
    check_eq(order[1], std::string{"warehouse:7x3"}, "warehouse second, with the payload intact");
}

void test_events_are_dispatched_by_type() {
    EventBus bus;
    const auto token = make_token();
    std::vector<int> created;
    std::vector<int> shipped;

    Subscription a = bus.subscribe<OrderCreated>(token,
                                                 [&created](const OrderCreated& e) { created.push_back(e.id); });
    Subscription b = bus.subscribe<OrderShipped>(token,
                                                 [&shipped](const OrderShipped& e) { shipped.push_back(e.id); });

    check_eq(bus.publish(OrderCreated{1, 1}), std::size_t{1}, "only the matching channel is used");
    check_eq(bus.publish(OrderCreated{2, 1}), std::size_t{1}, "and again");
    check_eq(bus.publish(OrderShipped{1}), std::size_t{1}, "the other type has its own observer");
    check_eq(bus.publish(Tick{5}), std::size_t{0}, "a type nobody subscribed to invokes nobody");

    check_eq(created.size(), std::size_t{2}, "the OrderCreated observer saw exactly its events");
    check_eq(shipped.size(), std::size_t{1}, "and the OrderShipped observer saw exactly its own");
    check_eq(bus.channel_count(), std::size_t{2}, "two channels exist; publishing Tick made none");
}

void test_expired_observer_is_skipped() {
    EventBus bus;
    auto token = make_token();
    int calls = 0;

    Subscription held = bus.subscribe<OrderCreated>(token, [&calls](const OrderCreated&) { ++calls; });
    check_eq(bus.publish(OrderCreated{1, 1}), std::size_t{1}, "the observer is live while the token is");
    check_eq(calls, 1, "and it ran");

    token.reset();  // the subscriber goes away without telling the bus
    check_eq(bus.observer_count<OrderCreated>(), std::size_t{0}, "the count already ignores it");
    check_eq(bus.prune_expired<OrderCreated>(), std::size_t{1}, "prune() finally drops the slot");
    check_eq(bus.prune_expired<OrderCreated>(), std::size_t{0}, "and is idempotent");
    check_eq(bus.publish(OrderCreated{2, 1}), std::size_t{0}, "publishing skips it");
    check_eq(calls, 1, "the dead handler was never called");
}

void test_subscription_handle_disconnects() {
    EventBus bus;
    const auto token = make_token();
    int calls = 0;

    {
        Subscription scoped =
            bus.subscribe<OrderCreated>(token, [&calls](const OrderCreated&) { ++calls; });
        check(scoped.connected(), "a fresh subscription is connected");
        check_eq(bus.publish(OrderCreated{1, 1}), std::size_t{1}, "and receives events");
    }

    check_eq(bus.observer_count<OrderCreated>(), std::size_t{0},
             "leaving the scope disconnected the observer, weak token or not");
    check_eq(bus.publish(OrderCreated{2, 1}), std::size_t{0}, "so nothing is delivered afterwards");
    check_eq(calls, 1, "exactly one delivery happened");
}

void test_observer_may_unsubscribe_during_dispatch() {
    EventBus bus;
    const auto token = make_token();
    int calls = 0;

    Subscription own;  // declared first so the handler can capture it by reference
    own = bus.subscribe<OrderCreated>(token, [&own, &calls](const OrderCreated&) {
        ++calls;
        own.disconnect();  // the re-entrancy that deadlocks a bus that dispatches under its lock
    });

    check_eq(bus.publish(OrderCreated{1, 1}), std::size_t{1}, "the observer ran");
    check_eq(calls, 1, "once");
    check(!own.connected(), "and it disconnected itself from inside the dispatch");
    check_eq(bus.publish(OrderCreated{2, 1}), std::size_t{0}, "so the next publish invokes nobody");
}

void test_observer_may_publish_during_dispatch() {
    EventBus bus;
    const auto token = make_token();
    std::vector<std::string> log;

    Subscription downstream = bus.subscribe<OrderShipped>(token, [&log](const OrderShipped& e) {
        log.push_back("shipped:" + std::to_string(e.id));
    });
    Subscription upstream = bus.subscribe<OrderCreated>(token, [&bus, &log](const OrderCreated& e) {
        log.push_back("created:" + std::to_string(e.id));
        bus.publish(OrderShipped{e.id});  // cascade, from inside a handler
    });

    check_eq(bus.publish(OrderCreated{3, 1}), std::size_t{1}, "the first publish completed");
    check_eq(log.size(), std::size_t{2}, "the nested publish ran too");
    check_eq(log[0], std::string{"created:3"}, "upstream first");
    check_eq(log[1], std::string{"shipped:3"}, "then the cascaded event");
}

void test_throwing_observer_does_not_break_the_bus() {
    EventBus bus;
    const auto token = make_token();
    int survivors = 0;

    Subscription thrower = bus.subscribe<OrderCreated>(token, [](const OrderCreated&) {
        throw std::runtime_error("observer failed");
    });
    Subscription survivor =
        bus.subscribe<OrderCreated>(token, [&survivors](const OrderCreated&) { ++survivors; });

    bool threw = false;
    try {
        bus.publish(OrderCreated{1, 1});
    } catch (const std::runtime_error& error) {
        threw = std::string_view{error.what()} == "observer failed";
    }
    check(threw, "the exception reaches the publisher instead of being swallowed");
    check_eq(survivors, 0, "observers after the throwing one are skipped for that publish");

    thrower.disconnect();  // the publisher decides what to do about a broken observer
    check_eq(bus.publish(OrderCreated{2, 1}), std::size_t{1}, "the bus still works afterwards");
    check_eq(survivors, 1, "and the remaining observer is reached");
}

void test_concurrent_publish_is_safe() {
    EventBus bus;
    const auto token = make_token();
    std::atomic<int> delivered{0};

    Subscription counter = bus.subscribe<OrderCreated>(token, [&delivered](const OrderCreated&) {
        delivered.fetch_add(1, std::memory_order_relaxed);
    });

    constexpr int kThreads = 4;
    constexpr int kPerThread = 250;
    std::vector<std::thread> publishers;
    publishers.reserve(kThreads + 2);
    for (int t = 0; t < kThreads; ++t) {
        publishers.emplace_back([&bus, t] {
            for (int n = 0; n < kPerThread; ++n) bus.publish(OrderCreated{t, n});
        });
    }
    // Meanwhile the registry is churned: subscribe and unsubscribe while publishes are in flight.
    for (int t = 0; t < 2; ++t) {
        publishers.emplace_back([&bus, token] {
            for (int n = 0; n < kPerThread; ++n) {
                Subscription throwaway =
                    bus.subscribe<OrderShipped>(token, [](const OrderShipped&) {});
                bus.publish(OrderShipped{n});
            }
        });
    }
    for (std::thread& publisher : publishers) publisher.join();

    check_eq(delivered.load(), kThreads * kPerThread,
             "exactly the expected number of deliveries, none lost, none duplicated");
    check_eq(bus.publish(Tick{1}), std::size_t{0}, "publishing a type nobody wants is free");
    counter.disconnect();
    check_eq(bus.observer_count(), std::size_t{0}, "the registry is empty once everything leaves");
}

int run_tests() {
    test_observers_receive_the_event();
    test_events_are_dispatched_by_type();
    test_expired_observer_is_skipped();
    test_subscription_handle_disconnects();
    test_observer_may_unsubscribe_during_dispatch();
    test_observer_may_publish_during_dispatch();
    test_throwing_observer_does_not_break_the_bus();
    test_concurrent_publish_is_safe();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::puts("== an event bus where losing a subscriber is not an error ==");
    EventBus bus;

    // Two widgets and one logger. Each "widget" is represented by a token the test/demo owns.
    auto dashboard = make_token();
    auto audited_widget = make_token();

    Subscription log_sub = bus.subscribe<OrderCreated>(
        dashboard, [](const OrderCreated& e) {
            std::printf("   [log] order %d, quantity %d\n", e.id, e.quantity);
        });
    Subscription metrics_sub = bus.subscribe<OrderCreated>(audited_widget, [](const OrderCreated& e) {
        std::printf("   [metrics] order %d counted\n", e.id);
    });

    std::puts("-- publish with two live observers --");
    std::printf("   observers invoked: %zu\n", bus.publish(OrderCreated{1, 4}));

    std::puts("-- drop one owner token: the bus keeps no reference to it --");
    audited_widget.reset();
    std::printf("   observers invoked: %zu\n", bus.publish(OrderCreated{2, 5}));
    std::printf("   slots pruned: %zu\n", bus.prune_expired<OrderCreated>());

    std::puts("-- cascade from inside a handler --");
    Subscription shipment = bus.subscribe<OrderShipped>(
        dashboard, [](const OrderShipped& e) { std::printf("   [ship] order %d left\n", e.id); });
    {
        Subscription cascade = bus.subscribe<OrderCreated>(dashboard, [&bus](const OrderCreated& e) {
            bus.publish(OrderShipped{e.id});
        });
        std::printf("   observers invoked: %zu\n", bus.publish(OrderCreated{3, 6}));
    }

    std::puts("-- everything unsubscribes by RAII --");
    std::printf("   channels: %zu  observers: %zu\n", bus.channel_count(), bus.observer_count());
}

}  // namespace

int main(int argc, char** argv) {
    const std::string_view mode = argc > 1 ? std::string_view{argv[1]} : std::string_view{};
    if (mode == "--selftest") {
        const int result = run_tests();
        if (result == 0) std::puts("all event_bus_observer tests passed");
        return result;
    }
    demo();
    return 0;
}
