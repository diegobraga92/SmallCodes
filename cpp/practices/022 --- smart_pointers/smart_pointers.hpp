/// @file
/// Ownership made explicit: `unique_ptr` is sole ownership, `shared_ptr` is shared, and a
/// `weak_ptr` back-reference is how you stop two shared owners from leaking each other.
#pragma once

#include <memory>
#include <string>

namespace ladder {

/// A tree node: `child_` is a strong (owning) edge downward, `parent_` is a weak (observing) edge
/// upward.  The weak edge is what makes a child back-pointer safe: no reference cycle, no leak.
class Node {
public:
    explicit Node(std::string name);
    ~Node();

    Node(const Node&) = delete;
    Node& operator=(const Node&) = delete;

    void set_child(std::shared_ptr<Node> child);
    void set_parent(const std::shared_ptr<Node>& parent);

    [[nodiscard]] std::shared_ptr<Node> child() const;
    [[nodiscard]] std::shared_ptr<Node> parent() const;  // locks the weak_ptr; null if gone
    [[nodiscard]] const std::string& name() const;

    /// How many `Node` objects are alive right now in this process.
    static int live_count();

private:
    std::string name_;
    std::shared_ptr<Node> child_;
    std::weak_ptr<Node> parent_;
};

/// Factory returning unique ownership.
[[nodiscard]] std::unique_ptr<Node> make_node(std::string name);

/// Factory returning shared ownership.
[[nodiscard]] std::shared_ptr<Node> make_shared_node(std::string name);

}  // namespace ladder
