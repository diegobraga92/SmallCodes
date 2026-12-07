/// @file
/// A pull-based generator coroutine: `co_yield` produces values lazily, and the caller decides how
/// many are computed by how far it iterates.  This is the smallest useful coroutine type.
#pragma once

#include <coroutine>
#include <cstddef>
#include <exception>
#include <iterator>
#include <utility>
#include <vector>

namespace ladder {

template <typename T>
class Generator {
public:
    struct promise_type {
        T current_value{};

        Generator get_return_object() { return Generator{Handle::from_promise(*this)}; }
        std::suspend_always initial_suspend() noexcept { return {}; }
        std::suspend_always final_suspend() noexcept { return {}; }
        void return_void() noexcept {}
        void unhandled_exception() { std::terminate(); }
        std::suspend_always yield_value(T value) {
            current_value = value;
            return {};
        }
    };

    using Handle = std::coroutine_handle<promise_type>;

    /// Input iterator over the produced values.
    class iterator {
    public:
        using iterator_category = std::input_iterator_tag;
        using difference_type = std::ptrdiff_t;
        using value_type = T;
        using reference = const T&;
        using pointer = const T*;

        iterator() = default;
        explicit iterator(Handle handle) : handle_(handle) {}

        const T& operator*() const { return handle_.promise().current_value; }
        iterator& operator++() {
            handle_.resume();
            if (handle_.done()) {
                handle_ = {};  // becomes the end iterator
            }
            return *this;
        }
        void operator++(int) { ++(*this); }
        bool operator==(const iterator& other) const { return handle_ == other.handle_; }
        bool operator!=(const iterator& other) const { return handle_ != other.handle_; }

    private:
        Handle handle_{};
    };

    explicit Generator(Handle handle) : handle_(handle) {}
    Generator(Generator&& other) noexcept : handle_(std::exchange(other.handle_, {})) {}
    Generator& operator=(Generator&& other) noexcept {
        if (this != &other) {
            if (handle_) {
                handle_.destroy();
            }
            handle_ = std::exchange(other.handle_, {});
        }
        return *this;
    }
    Generator(const Generator&) = delete;
    Generator& operator=(const Generator&) = delete;
    ~Generator() {
        if (handle_) {
            handle_.destroy();
        }
    }

    iterator begin() {
        if (!handle_) {
            return iterator{};
        }
        handle_.resume();  // run to the first co_yield
        if (handle_.done()) {
            return iterator{};
        }
        return iterator{handle_};
    }
    iterator end() { return iterator{}; }

private:
    Handle handle_{};
};

/// Yield `count` integers starting at `start`.
Generator<int> iota(int start, int count);

/// Yield the first `count` Fibonacci numbers (0, 1, 1, 2, ...).
Generator<int> fibonacci(int count);

/// Drain a generator into a vector (convenience for assertions).
std::vector<int> collect(Generator<int> generator);

}  // namespace ladder
