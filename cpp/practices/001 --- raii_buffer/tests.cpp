/// @file
#include <type_traits>
#include <utility>

#include <gtest/gtest.h>

#include "raii_buffer.hpp"

namespace {

static_assert(!std::is_copy_constructible_v<ladder::Buffer>);
static_assert(!std::is_copy_assignable_v<ladder::Buffer>);
static_assert(std::is_nothrow_move_constructible_v<ladder::Buffer>);
static_assert(std::is_nothrow_move_assignable_v<ladder::Buffer>);

TEST(Buffer, StartsZeroed) {
    ladder::Buffer buffer(4);
    ASSERT_EQ(buffer.size(), 4u);
    for (std::size_t i = 0; i < buffer.size(); ++i) {
        EXPECT_EQ(buffer[i], 0);
    }
}

TEST(Buffer, LiveCountReturnsToZeroInScope) {
    const int baseline = ladder::Buffer::live_count();
    {
        ladder::Buffer a(8);
        ladder::Buffer b(8);
        EXPECT_EQ(ladder::Buffer::live_count(), baseline + 2);
    }
    EXPECT_EQ(ladder::Buffer::live_count(), baseline);
}

TEST(Buffer, MoveTransfersOwnershipAndEmptiesSource) {
    ladder::Buffer source(3);
    source[0] = 7;
    ladder::Buffer moved(std::move(source));
    EXPECT_EQ(moved.size(), 3u);
    EXPECT_EQ(moved[0], 7);
    EXPECT_EQ(source.size(), 0u);
    EXPECT_EQ(source.data(), nullptr);
}

TEST(Buffer, MoveAssignmentReleasesOldBlockExactlyOnce) {
    const int baseline = ladder::Buffer::live_count();
    {
        ladder::Buffer target(2);
        ladder::Buffer source(5);
        target = std::move(source);
        EXPECT_EQ(target.size(), 5u);
        EXPECT_EQ(ladder::Buffer::live_count(), baseline + 2);
    }
    EXPECT_EQ(ladder::Buffer::live_count(), baseline);
}

using ladder::TrackedBuffer;

TEST(MoveSemantics, MoveConstructorStealsAndEmptiesSource) {
    TrackedBuffer::reset_counters();
    TrackedBuffer source(4);

    TrackedBuffer moved(std::move(source));

    EXPECT_EQ(moved.size(), 4U);
    EXPECT_EQ(source.size(), 0U);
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

    target = source;

    EXPECT_EQ(target.size(), 7U);
    EXPECT_EQ(source.size(), 7U);
    EXPECT_EQ(TrackedBuffer::copies(), 1);
}

TEST(MoveSemantics, MakeBufferNeedsNoVisibleCopyOrMove) {
    TrackedBuffer::reset_counters();
    const TrackedBuffer buffer = ladder::make_buffer(8);
    EXPECT_EQ(buffer.size(), 8U);
    EXPECT_EQ(TrackedBuffer::copies(), 0);
    EXPECT_EQ(TrackedBuffer::moves(), 0);
}

}  // namespace