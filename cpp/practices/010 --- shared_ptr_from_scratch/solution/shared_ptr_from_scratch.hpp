/// @file
/// Build `shared_ptr` / `weak_ptr` from scratch: a reference-counted control block,
/// atomic strong/weak counts, and the strong->weak ownership lifecycle.
#pragma once

#include <atomic>
#include <cstddef>
#include <utility>

namespace ladder {

template <class T>
class WeakPtr;

template <class T>
class SharedPtr {
public:
    SharedPtr() noexcept = default;

    /// Takes ownership of a heap object; `nullptr` yields an empty pointer.
    explicit SharedPtr(T* object) : control_(object ? new ControlBlock(object) : nullptr) {}

    SharedPtr(const SharedPtr& other) noexcept : control_(other.control_) {
        if (control_) {
            control_->strong.fetch_add(1, std::memory_order_relaxed);
        }
    }

    SharedPtr(SharedPtr&& other) noexcept : control_(other.control_) { other.control_ = nullptr; }

    SharedPtr& operator=(SharedPtr other) noexcept {  // copy-and-swap handles both cases
        swap(other);
        return *this;
    }

    ~SharedPtr() { release(); }

    [[nodiscard]] T* get() const noexcept { return control_ ? control_->object : nullptr; }
    T& operator*() const noexcept { return *get(); }
    T* operator->() const noexcept { return get(); }
    explicit operator bool() const noexcept { return get() != nullptr; }

    [[nodiscard]] long use_count() const noexcept {
        return control_ ? control_->strong.load(std::memory_order_relaxed) : 0;
    }

    void reset() noexcept {
        SharedPtr empty;
        swap(empty);
    }

    void swap(SharedPtr& other) noexcept { std::swap(control_, other.control_); }

private:
    friend class WeakPtr<T>;

    struct ControlBlock {
        explicit ControlBlock(T* object) : object(object) {}
        T* object;
        std::atomic<long> strong{1};
        std::atomic<long> weak{0};
    };

    void release() noexcept {
        if (!control_) {
            return;
        }
        // The last strong owner destroys the object and drops the control block's
        // implicit strong reference to itself; the block survives while weak refs exist.
        if (control_->strong.fetch_sub(1, std::memory_order_acq_rel) == 1) {
            delete control_->object;
            control_->object = nullptr;
            if (control_->weak.load(std::memory_order_acquire) == 0) {
                delete control_;
            }
        }
        control_ = nullptr;
    }

    ControlBlock* control_ = nullptr;
};

template <class T, class... Args>
[[nodiscard]] SharedPtr<T> make_shared(Args&&... args) {
    return SharedPtr<T>(new T(std::forward<Args>(args)...));
}

template <class T>
class WeakPtr {
public:
    WeakPtr() noexcept = default;

    WeakPtr(const SharedPtr<T>& owner) noexcept : control_(owner.control_) {
        if (control_) {
            control_->weak.fetch_add(1, std::memory_order_relaxed);
        }
    }

    WeakPtr(const WeakPtr& other) noexcept : control_(other.control_) {
        if (control_) {
            control_->weak.fetch_add(1, std::memory_order_relaxed);
        }
    }

    WeakPtr(WeakPtr&& other) noexcept : control_(other.control_) { other.control_ = nullptr; }

    WeakPtr& operator=(WeakPtr other) noexcept {
        swap(other);
        return *this;
    }

    ~WeakPtr() {
        if (control_ && control_->weak.fetch_sub(1, std::memory_order_acq_rel) == 1) {
            // Last weak reference: if the object is already gone, free the block.
            if (control_->strong.load(std::memory_order_acquire) == 0) {
                delete control_;
            }
        }
    }

    void swap(WeakPtr& other) noexcept { std::swap(control_, other.control_); }

    [[nodiscard]] bool expired() const noexcept {
        return !control_ || control_->strong.load(std::memory_order_acquire) == 0;
    }

    [[nodiscard]] long use_count() const noexcept {
        return control_ ? control_->strong.load(std::memory_order_acquire) : 0;
    }

    /// Promote to a strong reference; empty if the object was already destroyed.
    [[nodiscard]] SharedPtr<T> lock() const noexcept {
        if (expired()) {
            return {};
        }
        // Optimistically increment; if the count was already zero, back out.
        if (control_->strong.fetch_add(1, std::memory_order_acq_rel) == 0) {
            control_->strong.fetch_sub(1, std::memory_order_relaxed);
            return {};
        }
        SharedPtr<T> result;
        result.control_ = control_;
        return result;
    }

private:
    typename SharedPtr<T>::ControlBlock* control_ = nullptr;
};

}  // namespace ladder