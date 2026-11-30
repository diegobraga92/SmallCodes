#include "retry_policy.h"
#include "vehicle_service.h"

#include <chrono>
#include <iostream>

int main() {
    using namespace vehicle;

    VehicleService service;
    service.start();

    // Simulate events arriving from another vehicle subsystem.
    service.submit(TripEvent::StartRequested);
    service.submit(TripEvent::InitializationSucceeded);
    service.submit(TripEvent::CompletionRequested);

    // stop() closes the queue and waits for queued events to be processed.
    service.stop();

    std::cout << "Final trip state: "
              << to_string(service.current_state()) << '\n';

    // Demonstrate retry scheduling without actually sleeping or making
    // a network call. The caller decides when/how to wait.
    RetryPolicy retry(
        4,
        std::chrono::milliseconds(100),
        std::chrono::milliseconds(1000));

    for (unsigned attempt = 0; ; ++attempt) {
        const auto delay = retry.delay_for(attempt);

        if (!delay) {
            std::cout << "Retry budget exhausted\n";
            break;
        }

        std::cout << "Retry " << attempt + 1
                  << " after " << delay->count() << " ms\n";
    }

    return 0;
}
