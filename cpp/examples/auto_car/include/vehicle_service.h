#pragma once

#include "event_queue.h"
#include "trip_state_machine.h"

#include <atomic>
#include <thread>

namespace vehicle {

// This class represents a service that accepts events from other components
// and processes them on one background worker thread.
class VehicleService {
public:
    VehicleService() = default;
    ~VehicleService();

    // Start the worker. Calling start() more than once is ignored.
    void start();

    // Submit work from any producer thread.
    bool submit(TripEvent event);

    // Stop accepting work, drain queued events, and join the worker.
    void stop();

    TripState current_state() const;

private:
    void worker_loop();

    EventQueue<TripEvent> queue_;
    TripStateMachine state_machine_;
    std::thread worker_;
    std::atomic<bool> started_{false};
};

} // namespace vehicle
