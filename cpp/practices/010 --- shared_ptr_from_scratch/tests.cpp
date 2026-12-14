/// @file
#include <string>
#include <utility>

#include <gtest/gtest.h>

#include "shared_ptr_from_scratch.hpp"

namespace {

struct Tracked {
    explicit Tracked(std::string name) : name(std::move(name)) { ++live; }
    ~Tracked() { --live; }
    std::string name;
    static inline int live = 0;
};

TEST(SharedPtr, EmptyPointerIsNull) {
    ladder::SharedPtr<Tracked> ptr;
    EXPECT_FALSE(ptr);
    EXPECT_EQ(ptr.get(), nullptr);
    EXPECT_EQ(ptr.use_count(), 0);
}

TEST(SharedPtr, MakeSharedCountsOwners) {
    Tracked::live = 0;
    {
        auto first = ladder::make_shared<Tracked>("widget");
        EXPECT_EQ(first.use_count(), 1);
        EXPECT_EQ(Tracked::live, 1);

        auto second = first;
        EXPECT_EQ(first.use_count(), 2);
        EXPECT_EQ(second->name, "widget");

        second.reset();
        EXPECT_EQ(first.use_count(), 1);
        EXPECT_EQ(Tracked::live, 1);
    }
    EXPECT_EQ(Tracked::live, 0);
}

TEST(SharedPtr, MoveTransfersWithoutChangingCount) {
    Tracked::live = 0;
    auto source = ladder::make_shared<Tracked>("moved");
    auto target = std::move(source);
    EXPECT_FALSE(source);
    EXPECT_EQ(target.use_count(), 1);
    EXPECT_EQ(target->name, "moved");
    EXPECT_EQ(Tracked::live, 1);
}

TEST(SharedPtr, LastOwnerDestroysObject) {
    Tracked::live = 0;
    {
        auto owner = ladder::make_shared<Tracked>("only");
        EXPECT_EQ(Tracked::live, 1);
    }
    EXPECT_EQ(Tracked::live, 0);
}

TEST(WeakPtr, LockPromotesWhileAliveAndExpiresAfter) {
    Tracked::live = 0;
    ladder::WeakPtr<Tracked> observer;
    {
        auto owner = ladder::make_shared<Tracked>("observed");
        observer = owner;
        EXPECT_FALSE(observer.expired());
        EXPECT_EQ(observer.use_count(), 1);

        auto promoted = observer.lock();
        ASSERT_TRUE(promoted);
        EXPECT_EQ(promoted.use_count(), 2);
        EXPECT_EQ(promoted->name, "observed");
    }
    EXPECT_TRUE(observer.expired());
    EXPECT_FALSE(observer.lock());
    EXPECT_EQ(Tracked::live, 0);
}

}  // namespace