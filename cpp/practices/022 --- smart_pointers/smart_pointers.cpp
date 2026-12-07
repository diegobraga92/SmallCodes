/// @file
#include "smart_pointers.hpp"

#include <utility>

namespace ladder {
namespace {
int g_live = 0;  // count of live Node objects (tests are single-threaded)
}

Node::Node(std::string name) : name_(std::move(name)) { ++g_live; }

Node::~Node() { --g_live; }

void Node::set_child(std::shared_ptr<Node> child) { child_ = std::move(child); }

void Node::set_parent(const std::shared_ptr<Node>& parent) { parent_ = parent; }

std::shared_ptr<Node> Node::child() const { return child_; }

std::shared_ptr<Node> Node::parent() const { return parent_.lock(); }  // may be null

const std::string& Node::name() const { return name_; }

int Node::live_count() { return g_live; }

std::unique_ptr<Node> make_node(std::string name) {
    return std::make_unique<Node>(std::move(name));
}

std::shared_ptr<Node> make_shared_node(std::string name) {
    return std::make_shared<Node>(std::move(name));
}

}  // namespace ladder
