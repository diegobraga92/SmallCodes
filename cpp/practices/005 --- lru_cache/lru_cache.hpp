/// @file
/// LRU cache with O(1) `get` and `put`.  A doubly-linked list keeps usage order and a hash map
/// points into it, so neither operation ever searches for a key.
#pragma once

#include <cstddef>
#include <list>
#include <optional>
#include <unordered_map>

namespace ladder {

template <class Key, class Value>
class LruCache {
public:
    explicit LruCache(std::size_t capacity) : capacity_(capacity) {}

    /// Return the value for `key`, marking it most-recently used; `nullopt` if absent.
    std::optional<Value> get(const Key& key) {
        auto it = index_.find(key);
        if (it == index_.end()) {
            return std::nullopt;
        }
        order_.splice(order_.begin(), order_, it->second);  // O(1) move-to-front
        return it->second->second;
    }

    /// Insert or overwrite `key`.  An overwrite counts as a use.  Evicts the LRU entry when full.
    void put(const Key& key, Value value) {
        auto it = index_.find(key);
        if (it != index_.end()) {
            it->second->second = std::move(value);
            order_.splice(order_.begin(), order_, it->second);
            return;
        }
        if (order_.size() == capacity_) {
            if (capacity_ == 0) {
                return;  // a zero-capacity cache stores nothing
            }
            index_.erase(order_.back().first);  // evict least-recently-used
            order_.pop_back();
        }
        order_.emplace_front(key, std::move(value));
        index_[key] = order_.begin();
    }

    [[nodiscard]] std::size_t size() const noexcept { return order_.size(); }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }

private:
    std::size_t capacity_;
    std::list<std::pair<Key, Value>> order_;  // front = most recently used
    std::unordered_map<Key, typename std::list<std::pair<Key, Value>>::iterator> index_;
};

}  // namespace ladder
