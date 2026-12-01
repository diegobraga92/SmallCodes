#include "trip_state_machine.h"

namespace vehicle {

bool TripStateMachine::is_allowed(
    TripState from,
    TripEvent event,
    TripState& destination,
    std::string& reason) const {

    // Explicit transitions are easier to review than scattered boolean flags.
    // Every unlisted combination is rejected.

    switch (from) {
        case TripState::Idle:
            if (event == TripEvent::StartRequested) {
                destination = TripState::Initializing;
                reason = "Trip initialization started";
                return true;
            }
            break;

        case TripState::Initializing:
            if (event == TripEvent::InitializationSucceeded) {
                destination = TripState::Active;
                reason = "Trip is now active";
                return true;
            }
            if (event == TripEvent::FailureDetected) {
                destination = TripState::Error;
                reason = "Initialization failed";
                return true;
            }
            break;

        case TripState::Active:
            if (event == TripEvent::CompletionRequested) {
                destination = TripState::Completed;
                reason = "Trip completed";
                return true;
            }
            if (event == TripEvent::FailureDetected) {
                destination = TripState::Error;
                reason = "Failure detected during trip";
                return true;
            }
            break;

        case TripState::Completed:
        case TripState::Error:
            if (event == TripEvent::ResetRequested) {
                destination = TripState::Idle;
                reason = "Service returned to idle";
                return true;
            }
            break;
    }

    reason = "Event is not valid for the current state";
    return false;
}

TransitionResult TripStateMachine::apply(TripEvent event) {
    // Lock before reading or changing shared state.
    // Without this, two threads could observe the same old state and
    // make conflicting decisions.
    std::lock_guard<std::mutex> lock(mutex_);

    const TripState previous = state_;
    TripState destination = state_;
    std::string reason;

    const bool accepted =
        is_allowed(state_, event, destination, reason);

    if (accepted) {
        state_ = destination;
    }

    // Return both old and new state so callers can log/observe the transition.
    return TransitionResult{accepted, previous, state_, reason};
}

TripState TripStateMachine::state() const {
    // Even a read must be synchronized because another thread may write.
    std::lock_guard<std::mutex> lock(mutex_);
    return state_;
}

const char* to_string(TripState state) {
    switch (state) {
        case TripState::Idle: return "IDLE";
        case TripState::Initializing: return "INITIALIZING";
        case TripState::Active: return "ACTIVE";
        case TripState::Completed: return "COMPLETED";
        case TripState::Error: return "ERROR";
    }
    return "UNKNOWN";
}

} // namespace vehicle
