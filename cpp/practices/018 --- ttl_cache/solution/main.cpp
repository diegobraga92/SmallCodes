/// @file
/// A TTL cache with an injected clock: deterministic expiry tests, lazy removal
/// on read, and an explicit sweep for reclaiming expired entries.
#include <cassert>
#include <cstdint>
#include <functional>
#include <optional>
#include <string>
#include <unordered_map>
#include <utility>

namespace ladder {

template <class Key, class Value>
class TtlCache {
public:
    using Clock = std::function<std::int64_t()>;  // returns milliseconds

    TtlCache(std::int64_t ttl_ms, Clock now_ms) : ttl_ms_(ttl_ms), now_ms_(std::move(now_ms)) {}

    void put(const Key& key, Value value) {
        entries_[key] = Entry{std::move(value), now_ms_() + ttl_ms_};
    }

    std::optional<Value> get(const Key& key) {
        auto it = entries_.find(key);
        if (it == entries_.end()) {
            return std::nullopt;
        }
        if (it->second.expires_at <= now_ms_()) {
            entries_.erase(it);
            return std::nullopt;
        }
        return it->second.value;
    }

    /// Remove every expired entry; returns how many were removed.
    std::size_t sweep() {
        const std::int64_t now = now_ms_();
        std::size_t removed = 0;
        for (auto it = entries_.begin(); it != entries_.end();) {
            if (it->second.expires_at <= now) {
                it = entries_.erase(it);
                ++removed;
            } else {
                ++it;
            }
        }
        return removed;
    }

    [[nodiscard]] std::size_t size() const noexcept { return entries_.size(); }

private:
    struct Entry {
        Value value;
        std::int64_t expires_at;
    };

    std::int64_t ttl_ms_;
    Clock now_ms_;
    std::unordered_map<Key, Entry> entries_;
};

}  // namespace ladder

int main() {
    std::int64_t now = 0;
    ladder::TtlCache<std::string, int> cache(1000, [&now] { return now; });

    cache.put("a", 1);
    cache.put("b", 2);
    assert(cache.size() == 2);

    now = 500;
    assert(cache.get("a") == 1);
    assert(cache.get("missing") == std::nullopt);

    now = 1000;  // exactly at the expiry boundary: expired
    assert(cache.get("a") == std::nullopt);
    assert(cache.size() == 1);  // lazy erase removed "a"

    now = 1500;
    assert(cache.get("b") == std::nullopt);
    assert(cache.sweep() == 0);  // already removed lazily
    assert(cache.size() == 0);

    // Overwriting resets the deadline.
    now = 2000;
    cache.put("k", 1);
    now = 2500;
    cache.put("k", 2);
    now = 2900;
    assert(cache.get("k") == 2);
    now = 3100;
    assert(cache.get("k") == 2);  // old deadline (3000) passed; overwrite extended it to 3500
    now = 3500;
    assert(cache.sweep() == 1);
    assert(cache.size() == 0);
    return 0;
}