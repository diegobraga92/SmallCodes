/// @file
#include <stdexcept>

#include <gtest/gtest.h>

#include "ring_buffer.hpp"

namespace {

TEST(RingBuffer, FifoOrderBeforeWrapping) {
    ladder::RingBuffer buffer(3);
    EXPECT_TRUE(buffer.empty());
    EXPECT_EQ(buffer.push(1), std::nullopt);
    EXPECT_EQ(buffer.push(2), std::nullopt);
    EXPECT_EQ(buffer.front(), 1);
    EXPECT_EQ(buffer.back(), 2);
    EXPECT_EQ(buffer.pop_front(), 1);
    EXPECT_EQ(buffer.pop_front(), 2);
    EXPECT_TRUE(buffer.empty());
    EXPECT_EQ(buffer.pop_front(), std::nullopt);
}

TEST(RingBuffer, WrapsAroundWithoutShifting) {
    ladder::RingBuffer buffer(3);
    for (int v : {1, 2, 3}) {
        buffer.push(v);
    }
    EXPECT_TRUE(buffer.full());
    EXPECT_EQ(buffer.pop_front(), 1);
    buffer.push(4);  // reuses the slot freed at the front -> indices wrap
    EXPECT_EQ(buffer.get(0), 2);
    EXPECT_EQ(buffer.get(1), 3);
    EXPECT_EQ(buffer.get(2), 4);
    EXPECT_EQ(buffer.back(), 4);
}

TEST(RingBuffer, FullPushDisplacesOldest) {
    ladder::RingBuffer buffer(2);
    EXPECT_EQ(buffer.push(10), std::nullopt);
    EXPECT_EQ(buffer.push(20), std::nullopt);
    EXPECT_EQ(buffer.push(30), 10);   // 10 was the oldest and is displaced
    EXPECT_EQ(buffer.front(), 20);
    EXPECT_EQ(buffer.back(), 30);
    EXPECT_EQ(buffer.size(), 2u);
}

TEST(RingBuffer, GetOutOfRangeIsNullopt) {
    ladder::RingBuffer buffer(2);
    buffer.push(5);
    EXPECT_EQ(buffer.get(0), 5);
    EXPECT_EQ(buffer.get(1), std::nullopt);
}

TEST(RingBuffer, ZeroCapacityIsRejected) {
    EXPECT_THROW(ladder::RingBuffer(0), std::invalid_argument);
}

}  // namespace
