/// @file
/// A fixed-size free-list pool allocator: O(1) allocate/deallocate, no per-object
/// heap traffic, and blocks reused from an intrusive singly-linked free list.
#include <algorithm>
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <new>
#include <vector>

namespace ladder {

class PoolAllocator {
public:
    PoolAllocator(std::size_t block_size, std::size_t capacity)
        : block_size_(align_up(std::max(block_size, sizeof(FreeNode)))),
          capacity_(capacity),
          raw_(static_cast<std::byte*>(::operator new(block_size_ * capacity_,
                                                      std::align_val_t{alignof(std::max_align_t)}))) {
        // Thread the aligned blocks onto the free list.
        for (std::size_t i = 0; i < capacity_; ++i) {
            auto* node = reinterpret_cast<FreeNode*>(raw_ + i * block_size_);
            node->next = free_list_;
            free_list_ = node;
        }
    }

    ~PoolAllocator() {
        assert(in_use_ == 0 && "all pool blocks must be returned before destruction");
        ::operator delete(raw_, std::align_val_t{alignof(std::max_align_t)});
    }

    PoolAllocator(const PoolAllocator&) = delete;
    PoolAllocator& operator=(const PoolAllocator&) = delete;

    void* allocate() noexcept {
        if (!free_list_) {
            return nullptr;
        }
        FreeNode* node = free_list_;
        free_list_ = node->next;
        ++in_use_;
        return node;
    }

    void deallocate(void* pointer) noexcept {
        if (!pointer) {
            return;
        }
        auto* node = static_cast<FreeNode*>(pointer);
        node->next = free_list_;  // LIFO reuse keeps hot blocks hot
        free_list_ = node;
        --in_use_;
    }

    [[nodiscard]] std::size_t block_size() const noexcept { return block_size_; }
    [[nodiscard]] std::size_t capacity() const noexcept { return capacity_; }
    [[nodiscard]] std::size_t in_use() const noexcept { return in_use_; }
    [[nodiscard]] std::size_t available() const noexcept { return capacity_ - in_use_; }

private:
    struct FreeNode {
        FreeNode* next;
    };

    static constexpr std::size_t align_up(std::size_t bytes) noexcept {
        constexpr std::size_t alignment = alignof(std::max_align_t);
        return (bytes + alignment - 1) & ~(alignment - 1);
    }

    std::size_t block_size_;
    std::size_t capacity_;
    std::byte* raw_;
    FreeNode* free_list_ = nullptr;
    std::size_t in_use_ = 0;
};

}  // namespace ladder

int main() {
    ladder::PoolAllocator pool(24, 3);
    assert(pool.block_size() % alignof(std::max_align_t) == 0);
    assert(pool.capacity() == 3);
    assert(pool.available() == 3);

    void* a = pool.allocate();
    void* b = pool.allocate();
    void* c = pool.allocate();
    assert(a && b && c);
    assert(pool.allocate() == nullptr);  // exhausted
    assert(pool.in_use() == 3 && pool.available() == 0);

    pool.deallocate(b);
    pool.deallocate(a);
    assert(pool.in_use() == 1);
    assert(pool.allocate() == a);  // LIFO: last freed is reused first
    assert(pool.allocate() == b);

    pool.deallocate(a);
    pool.deallocate(b);
    pool.deallocate(c);
    assert(pool.in_use() == 0 && pool.available() == 3);

    // Blocks must be suitably aligned for any type.
    for (int i = 0; i < 3; ++i) {
        void* p = pool.allocate();
        assert(reinterpret_cast<std::uintptr_t>(p) % alignof(std::max_align_t) == 0);
        pool.deallocate(p);
    }
    return 0;
}