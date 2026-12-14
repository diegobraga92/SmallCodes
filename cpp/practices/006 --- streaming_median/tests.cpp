/// @file
#include <gtest/gtest.h>

#include "streaming_median.hpp"

namespace {

TEST(StreamingMedian, SingleValue) {
    ladder::StreamingMedian m;
    m.add(42);
    EXPECT_DOUBLE_EQ(m.median(), 42.0);
    EXPECT_EQ(m.size(), 1u);
}

TEST(StreamingMedian, OddCountIsMiddleElement) {
    ladder::StreamingMedian m;
    for (int v : {5, 1, 3}) {
        m.add(v);
    }
    EXPECT_DOUBLE_EQ(m.median(), 3.0);  // sorted: 1 3 5
}

TEST(StreamingMedian, EvenCountAveragesTheTwoMiddles) {
    ladder::StreamingMedian m;
    for (int v : {4, 1, 3, 2}) {
        m.add(v);
    }
    EXPECT_DOUBLE_EQ(m.median(), 2.5);  // sorted: 1 2 3 4 -> (2+3)/2
}

TEST(StreamingMedian, MedianUpdatesAsValuesArrive) {
    ladder::StreamingMedian m;
    m.add(10);
    EXPECT_DOUBLE_EQ(m.median(), 10.0);
    m.add(2);
    EXPECT_DOUBLE_EQ(m.median(), 6.0);  // (2+10)/2
    m.add(9);
    EXPECT_DOUBLE_EQ(m.median(), 9.0);  // 2 9 10
    m.add(-5);
    EXPECT_DOUBLE_EQ(m.median(), 5.5);  // -5 2 9 10 -> (2+9)/2
}

TEST(StreamingMedian, HandlesDuplicates) {
    ladder::StreamingMedian m;
    for (int v : {7, 7, 7, 7}) {
        m.add(v);
    }
    EXPECT_DOUBLE_EQ(m.median(), 7.0);
}

}  // namespace
