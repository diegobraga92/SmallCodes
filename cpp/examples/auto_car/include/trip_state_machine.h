#pragma once

#include <mutex>
#include <string>

namespace vehicle {

// These are the states that a trip can occupy.
// An enum class prevents accidental conversion to/from integers.
enum class TripState {
    Idle,
    Initializing,
    Active,
    Completed,
    Error
};

// Events are requests or facts that may cause a state transition.
enum class TripEvent {
    StartRequested,
    InitializationSucceeded,
    CompletionRequested,
    FailureDetected,
    ResetRequested
};

// A small result type makes it clear whether an event was accepted.
struct TransitionResult {
    bool accepted;
    TripState previous;
    TripState current;
    std::string reason;
};

class TripStateMachine {
public:
    // A new service starts with no active trip.
    TripStateMachine() = default;

    // Apply one event. The method is thread-safe.
    TransitionResult apply(TripEvent event);

    // Return a consistent snapshot of the current state.
    TripState state() const;

private:
    // Decide whether a transition is legal.
    // This helper is called while mutex_ is already locked.
    bool is_allowed(TripState from, TripEvent event,
                    TripState& destination, std::string& reason) const;

    mutable std::mutex mutex_;
    TripState state_{TripState::Idle};
};

const char* to_string(TripState state);

} // namespace vehicle
