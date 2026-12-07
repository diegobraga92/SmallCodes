/// @file
#include <type_traits>
#include <utility>

#include <gtest/gtest.h>

#include "classes_raii.hpp"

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
    EXPECT_EQ(source.size(), 0u);   // moved-from is valid but empty
    EXPECT_EQ(source.data(), nullptr);
}

TEST(Buffer, MoveAssignmentReleasesOldBlockExactlyOnce) {
    const int baseline = ladder::Buffer::live_count();
    {
        ladder::Buffer target(2);
        ladder::Buffer source(5);
        target = std::move(source);
        EXPECT_EQ(target.size(), 5u);
        EXPECT_EQ(ladder::Buffer::live_count(), baseline + 2);  // still two owners: target + empty source
    }
    EXPECT_EQ(ladder::Buffer::live_count(), baseline);
}

}  // namespace
