/// @file
#include <thread>

#include <gtest/gtest.h>

#include "bounded_blocking_queue.hpp"

namespace {

TEST(BoundedQueue, FifoOrder) {
    ladder::BoundedQueue queue(3);
    queue.push(1);
    queue.push(2);
    queue.push(3);
    EXPECT_EQ(queue.pop(), 1);
    EXPECT_EQ(queue.pop(), 2);
    EXPECT_EQ(queue.pop(), 3);
}

TEST(BoundedQueue, CloseDrainsThenEnds) {
    ladder::BoundedQueue queue(4);
    queue.push(10);
    queue.push(20);
    queue.close();
    EXPECT_EQ(queue.pop(), 10);        // already-queued items are still delivered
    EXPECT_EQ(queue.pop(), 20);
    EXPECT_EQ(queue.pop(), std::nullopt);  // closed and drained
}

TEST(BoundedQueue, PushAfterCloseIsRefused) {
    ladder::BoundedQueue queue(2);
    queue.close();
    EXPECT_FALSE(queue.push(1));
    EXPECT_EQ(queue.pop(), std::nullopt);
}

TEST(BoundedQueue, ProducerConsumerSumAcrossThreads) {
    ladder::BoundedQueue queue(2);  // tiny capacity forces real backpressure
    std::thread producer([&queue] {
        for (int i = 0; i < 100; ++i) {
            queue.push(i);
        }
        queue.close();
    });

    long long sum = 0;
    int count = 0;
    while (const auto value = queue.pop()) {
        sum += *value;
        ++count;
    }
    producer.join();

    EXPECT_EQ(count, 100);
    EXPECT_EQ(sum, 4950);  // 0 + 1 + ... + 99
}

}  // namespace
