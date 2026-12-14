/// @file
/// Starter contract for `SharedPtr` / `WeakPtr`: declare the types here and add
/// the control block, reference counting and lifecycle logic.
#pragma once

#include <cstddef>
#include <utility>

namespace ladder {

template <class T>
class WeakPtr;

template <class T>
class SharedPtr {
public:
    SharedPtr() noexcept;
    explicit SharedPtr(T* object);
    SharedPtr(const SharedPtr& other) noexcept;
    SharedPtr(SharedPtr&& other) noexcept;
    SharedPtr& operator=(SharedPtr other) noexcept;
    ~SharedPtr();

    [[nodiscard]] T* get() const noexcept;
    T& operator*() const noexcept;
    T* operator->() const noexcept;
    explicit operator bool() const noexcept;
    [[nodiscard]] long use_count() const noexcept;
    void reset() noexcept;
    void swap(SharedPtr& other) noexcept;

private:
    friend class WeakPtr<T>;
    struct ControlBlock;
    ControlBlock* control_ = nullptr;
};

template <class T, class... Args>
[[nodiscard]] SharedPtr<T> make_shared(Args&&... args);

template <class T>
class WeakPtr {
public:
    WeakPtr() noexcept;
    WeakPtr(const SharedPtr<T>& owner) noexcept;
    WeakPtr(const WeakPtr& other) noexcept;
    WeakPtr(WeakPtr&& other) noexcept;
    WeakPtr& operator=(WeakPtr other) noexcept;
    ~WeakPtr();

    void swap(WeakPtr& other) noexcept;
    [[nodiscard]] bool expired() const noexcept;
    [[nodiscard]] long use_count() const noexcept;
    [[nodiscard]] SharedPtr<T> lock() const noexcept;

private:
    typename SharedPtr<T>::ControlBlock* control_ = nullptr;
};

}  // namespace ladder