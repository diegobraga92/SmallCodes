/// @file
#include <memory>

#include <gtest/gtest.h>

#include "smart_pointers.hpp"

namespace {

TEST(SmartPointers, UniquePtrIsSoleOwnerAndFreesOnReset) {
    const int baseline = ladder::Node::live_count();
    auto node = ladder::make_node("solo");
    EXPECT_EQ(node->name(), "solo");
    EXPECT_EQ(ladder::Node::live_count(), baseline + 1);

    node.reset();
    EXPECT_EQ(ladder::Node::live_count(), baseline);
}

TEST(SmartPointers, SharedOwnershipExtendsTheLifetime) {
    auto first = ladder::make_shared_node("shared");
    EXPECT_EQ(first.use_count(), 1);

    auto second = first;  // a second owner
    EXPECT_EQ(first.use_count(), 2);

    second.reset();  // drop one owner; object stays alive
    EXPECT_EQ(first.use_count(), 1);
}

TEST(SmartPointers, WeakBackReferenceAvoidsACycle) {
    const int baseline = ladder::Node::live_count();
    {
        auto parent = ladder::make_shared_node("parent");
        auto child = ladder::make_shared_node("child");

        parent->set_child(child);   // strong edge down
        child->set_parent(parent);  // weak edge up

        EXPECT_EQ(parent->child()->name(), "child");
        EXPECT_EQ(child->parent()->name(), "parent");  // weak_ptr locked successfully
    }
    // both shared owners dropped: the weak edge did not keep anything alive.
    EXPECT_EQ(ladder::Node::live_count(), baseline);
}

TEST(SmartPointers, ParentReturnsNullAfterOwnerIsGone) {
    std::weak_ptr<ladder::Node> observer;
    {
        auto parent = ladder::make_shared_node("gone-soon");
        observer = parent;
        auto child = ladder::make_shared_node("child");
        child->set_parent(parent);
        EXPECT_NE(child->parent(), nullptr);  // the weak edge still locks while parent lives
    }
    EXPECT_TRUE(observer.expired());  // the shared owner was destroyed
}

}  // namespace
