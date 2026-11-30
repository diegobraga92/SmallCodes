#include "event_queue.h"

#include <gtest/gtest.h>
#include <thread>

using namespace vehicle;

TEST(EventQueueTest, TransfersAnItem) {
    EventQueue<int> queue;

    EXPECT_TRUE(queue.push(42));

    const auto item = queue.wait_and_pop();

    ASSERT_TRUE(item.has_value());
    EXPECT_EQ(*item, 42);
}

TEST(EventQueueTest, CloseRejectsNewItemsAndWakesWaiter) {
    EventQueue<int> queue;
    std::optional<int> result;

    std::thread consumer([&] {
        result = queue.wait_and_pop();
    });

    queue.close();
    consumer.join();

    EXPECT_FALSE(result.has_value());
    EXPECT_FALSE(queue.push(7));
}
