/// @file
#include <cstdio>

#include "smart_pointers.hpp"

int main() {
    {
        auto parent = ladder::make_shared_node("parent");
        auto child = ladder::make_shared_node("child");
        parent->set_child(child);
        child->set_parent(parent);  // weak, so no leak

        std::printf("child of %s is %s\n", parent->name().c_str(),
                    parent->child()->name().c_str());
        std::printf("live nodes: %d\n", ladder::Node::live_count());
        std::printf("parent use_count: %ld\n", parent.use_count());
    }
    std::printf("live nodes after scope: %d\n", ladder::Node::live_count());
    return 0;
}
