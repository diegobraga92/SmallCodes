#include "trip_state_machine.h"

#include <gtest/gtest.h>

using namespace vehicle;

TEST(TripStateMachineTest, FollowsValidTripLifecycle) {
    TripStateMachine machine;

    EXPECT_EQ(machine.state(), TripState::Idle);

    EXPECT_TRUE(machine.apply(TripEvent::StartRequested).accepted);
    EXPECT_EQ(machine.state(), TripState::Initializing);

    EXPECT_TRUE(machine.apply(
        TripEvent::InitializationSucceeded).accepted);
    EXPECT_EQ(machine.state(), TripState::Active);

    EXPECT_TRUE(machine.apply(
        TripEvent::CompletionRequested).accepted);
    EXPECT_EQ(machine.state(), TripState::Completed);
}

TEST(TripStateMachineTest, RejectsInvalidTransition) {
    TripStateMachine machine;

    // A trip cannot be completed before it has started.
    const auto result =
        machine.apply(TripEvent::CompletionRequested);

    EXPECT_FALSE(result.accepted);
    EXPECT_EQ(machine.state(), TripState::Idle);
}

TEST(TripStateMachineTest, CanRecoverFromErrorWithReset) {
    TripStateMachine machine;

    machine.apply(TripEvent::StartRequested);
    machine.apply(TripEvent::FailureDetected);

    EXPECT_EQ(machine.state(), TripState::Error);

    machine.apply(TripEvent::ResetRequested);
    EXPECT_EQ(machine.state(), TripState::Idle);
}
