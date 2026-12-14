/// @file
/// Capstone: a small task engine that pulls together the ladder — containers, algorithms,
/// `std::function`, and threads.  Tasks run in priority order sequentially, or concurrently with a
/// deterministic result map keyed by task id.
#pragma once

#include <cstddef>
#include <functional>
#include <map>
#include <vector>

namespace ladder {

class TaskEngine {
public:
    /// Register a task with a priority (higher runs first) and a unit of work returning an int.
    void add(int id, int priority, std::function<int()> work);

    /// Run sequentially, highest priority first (ties broken by id ascending).  Returns the ids in
    /// execution order and fills `results()`.
    [[nodiscard]] std::vector<int> run();

    /// Run concurrently on up to `workers` threads.  Results are keyed by id, so the returned map
    /// is identical regardless of completion order.
    [[nodiscard]] std::map<int, int> run_parallel(unsigned workers);

    [[nodiscard]] std::size_t size() const { return tasks_.size(); }
    [[nodiscard]] const std::map<int, int>& results() const { return results_; }

private:
    struct Task {
        int id;
        int priority;
        std::function<int()> work;
    };

    std::vector<Task> tasks_;
    std::map<int, int> results_;
};

}  // namespace ladder
