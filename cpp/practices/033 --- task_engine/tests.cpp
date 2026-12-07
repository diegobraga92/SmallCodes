/// @file
#include <map>
#include <vector>

#include <gtest/gtest.h>

#include "task_engine.hpp"

namespace {

TEST(TaskEngine, RunsInPriorityOrderWithIdTieBreak) {
    ladder::TaskEngine engine;
    engine.add(1, 10, [] { return 100; });
    engine.add(2, 20, [] { return 200; });
    engine.add(3, 20, [] { return 300; });

    const std::vector<int> order = engine.run();

    // priority 20 first (ids 2 then 3), then priority 10 (id 1)
    EXPECT_EQ(order, (std::vector<int>{2, 3, 1}));
    EXPECT_EQ(engine.results().at(2), 200);
    EXPECT_EQ(engine.results().at(3), 300);
    EXPECT_EQ(engine.results().at(1), 100);
}

TEST(TaskEngine, ParallelResultsAreDeterministicByKey) {
    ladder::TaskEngine engine;
    for (int id = 1; id <= 20; ++id) {
        engine.add(id, id % 5, [id] { return id * id; });
    }

    const std::map<int, int> results = engine.run_parallel(4);

    ASSERT_EQ(results.size(), 20U);
    for (int id = 1; id <= 20; ++id) {
        EXPECT_EQ(results.at(id), id * id);
    }
}

TEST(TaskEngine, SumOfResultsAcrossTasks) {
    ladder::TaskEngine engine;
    engine.add(1, 0, [] { return 1; });
    engine.add(2, 0, [] { return 2; });
    engine.add(3, 0, [] { return 3; });

    (void)engine.run();  // run() returns the order; here we only care about the results map

    long sum = 0;
    for (const auto& [id, value] : engine.results()) {
        sum += value;
    }
    EXPECT_EQ(sum, 6);
}

TEST(TaskEngine, EmptyEngineReturnsEmpty) {
    ladder::TaskEngine engine;
    EXPECT_EQ(engine.size(), 0U);
    EXPECT_TRUE(engine.run().empty());
    EXPECT_TRUE(engine.run_parallel(2).empty());
}

}  // namespace
