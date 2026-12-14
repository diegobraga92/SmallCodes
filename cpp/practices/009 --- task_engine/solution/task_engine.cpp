/// @file
#include "task_engine.hpp"

#include <algorithm>
#include <atomic>
#include <mutex>
#include <thread>
#include <utility>

namespace ladder {

void TaskEngine::add(int id, int priority, std::function<int()> work) {
    tasks_.push_back(Task{id, priority, std::move(work)});
}

std::vector<int> TaskEngine::run() {
    results_.clear();

    std::vector<Task> ordered = tasks_;  // std::function is copyable
    std::sort(ordered.begin(), ordered.end(), [](const Task& a, const Task& b) {
        if (a.priority != b.priority) {
            return a.priority > b.priority;  // higher priority first
        }
        return a.id < b.id;  // stable-ish tie-break by id
    });

    std::vector<int> order;
    order.reserve(ordered.size());
    for (const Task& task : ordered) {
        results_[task.id] = task.work ? task.work() : 0;
        order.push_back(task.id);
    }
    return order;
}

std::map<int, int> TaskEngine::run_parallel(unsigned workers) {
    results_.clear();
    if (tasks_.empty()) {
        return results_;
    }
    if (workers == 0) {
        workers = 1;
    }

    std::atomic<std::size_t> next{0};
    std::mutex results_mutex;
    auto worker = [this, &next, &results_mutex]() {
        while (true) {
            const std::size_t index = next.fetch_add(1, std::memory_order_relaxed);
            if (index >= tasks_.size()) {
                return;
            }
            const Task& task = tasks_[index];
            const int value = task.work ? task.work() : 0;
            std::lock_guard<std::mutex> lock(results_mutex);
            results_[task.id] = value;
        }
    };

    std::vector<std::thread> pool;
    for (unsigned t = 0; t < workers; ++t) {
        pool.emplace_back(worker);
    }
    for (auto& thread : pool) {
        thread.join();
    }
    return results_;
}

}  // namespace ladder
