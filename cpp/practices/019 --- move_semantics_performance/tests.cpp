/// @file
#include <utility>

#include <gtest/gtest.h>

#include "move_semantics_performance.hpp"

namespace {

using ladder::TrackedBuffer;

TEST(MoveSemantics, MoveConstructorStealsAndEmptiesSource) {
    TrackedBuffer::reset_counters();
    TrackedBuffer source(4);

    TrackedBuffer moved(std::move(source));

    EXPECT_EQ(moved.size(), 4U);
    EXPECT_EQ(source.size(), 0U);  // moved-from object is valid but empty
    EXPECT_EQ(TrackedBuffer::moves(), 1);
    EXPECT_EQ(TrackedBuffer::copies(), 0);
}

TEST(MoveSemantics, CopyConstructorDuplicatesAndKeepsSource) {
    TrackedBuffer::reset_counters();
    TrackedBuffer source(3);

    TrackedBuffer copy(source);

    EXPECT_EQ(copy.size(), 3U);
    EXPECT_EQ(source.size(), 3U);
    EXPECT_EQ(TrackedBuffer::copies(), 1);
    EXPECT_EQ(TrackedBuffer::moves(), 0);
}

TEST(MoveSemantics, MoveAssignmentReleasesThenSteals) {
    TrackedBuffer::reset_counters();
    TrackedBuffer source(2);
    TrackedBuffer target(5);

    target = std::move(source);

    EXPECT_EQ(target.size(), 2U);
    EXPECT_EQ(source.size(), 0U);
    EXPECT_EQ(TrackedBuffer::moves(), 1);
}

TEST(MoveSemantics, CopyAssignmentProducesOneDeepCopy) {
    TrackedBuffer::reset_counters();
    TrackedBuffer source(7);
    TrackedBuffer target(1);

    target = source;  // copy-swap does exactly one deep copy

    EXPECT_EQ(target.size(), 7U);
    EXPECT_EQ(source.size(), 7U);
    EXPECT_EQ(TrackedBuffer::copies(), 1);
}

TEST(MoveSemantics, MakeBufferNeedsNoVisibleCopyOrMove) {
    TrackedBuffer::reset_counters();
    const TrackedBuffer buffer = ladder::make_buffer(8);
    EXPECT_EQ(buffer.size(), 8U);
    // guaranteed copy elision: the returned prvalue is built directly into `buffer`.
    EXPECT_EQ(TrackedBuffer::copies(), 0);
    EXPECT_EQ(TrackedBuffer::moves(), 0);
}

}  // namespace
