#include "vehicle_service.h"

namespace vehicle {

VehicleService::~VehicleService() {
    // Destructors must not leave a joinable std::thread behind.
    stop();
}

void VehicleService::start() {
    bool expected = false;

    // compare_exchange makes start safe if multiple callers race to start it.
    if (!started_.compare_exchange_strong(expected, true)) {
        return;
    }

    worker_ = std::thread(&VehicleService::worker_loop, this);
}

bool VehicleService::submit(TripEvent event) {
    // The queue itself checks whether it has been closed.
    return queue_.push(event);
}

void VehicleService::stop() {
    bool expected = true;

    // Only the caller that changes true -> false performs shutdown.
    if (!started_.compare_exchange_strong(expected, false)) {
        return;
    }

    queue_.close();

    if (worker_.joinable()) {
        // join() waits until the worker has processed queued events and exited.
        worker_.join();
    }
}

TripState VehicleService::current_state() const {
    return state_machine_.state();
}

void VehicleService::worker_loop() {
    while (true) {
        auto event = queue_.wait_and_pop();

        // nullopt means the queue is closed and empty.
        if (!event.has_value()) {
            break;
        }

        // In a real service, this is where structured logging, metrics,
        // tracing, and calls to other components might be added.
        const auto result = state_machine_.apply(*event);

        // We intentionally do not crash the worker for an invalid event.
        // A production implementation would log the rejection and include
        // useful context (event ID, source, current state, timestamp).
        (void)result;
    }
}

} // namespace vehicle
