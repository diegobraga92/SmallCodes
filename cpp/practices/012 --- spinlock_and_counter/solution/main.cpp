/// @file
/// A user-space spinlock plus a counter guarded by it. Spinning is the right
/// tool only for very short critical sections; the test proves mutual exclusion
/// under real contention.
#include <atomic>
#include <cassert>
#include <thread>
#include <vector>

namespace ladder {

class SpinLock {
public:
    void lock() noexcept {
        while (flag_.test_and_set(std::memory_order_acquire)) {
            // Test without writing while another thread holds the lock.
            while (flag_.test(std::memory_order_relaxed)) {
                std::this_thread::yield();
            }
        }
    }

    void unlock() noexcept { flag_.clear(std::memory_order_release); }

private:
    std::atomic_flag flag_ = ATOMIC_FLAG_INIT;
};

class LockGuard {
public:
    explicit LockGuard(SpinLock& lock) : lock_(lock) { lock_.lock(); }
    ~LockGuard() { lock_.unlock(); }
    LockGuard(const LockGuard&) = delete;
    LockGuard& operator=(const LockGuard&) = delete;

private:
    SpinLock& lock_;
};

class Counter {
public:
    void increment() {
        LockGuard guard(lock_);
        ++value_;  // not atomic on purpose: the spinlock provides exclusion
    }

    [[nodiscard]] long value() const {
        LockGuard guard(lock_);
        return value_;
    }

private:
    mutable SpinLock lock_;
    long value_ = 0;
};

}  // namespace ladder

int main() {
    ladder::Counter counter;
    constexpr int threads = 4;
    constexpr int increments_per_thread = 50'000;
    std::vector<std::thread> workers;
    for (int i = 0; i < threads; ++i) {
        workers.emplace_back([&counter] {
            for (int j = 0; j < increments_per_thread; ++j) {
                counter.increment();
            }
        });
    }
    for (auto& worker : workers) {
        worker.join();
    }
    assert(counter.value() == threads * increments_per_thread);

    // A LockGuard must release even on early return.
    ladder::SpinLock lock;
    {
        ladder::LockGuard guard(lock);
    }
    {
        ladder::LockGuard guard(lock);  // would deadlock if the previous guard leaked
    }
    return 0;
}