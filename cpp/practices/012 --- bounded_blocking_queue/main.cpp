/// @file
#include <cstdio>
#include <thread>

#include "bounded_blocking_queue.hpp"

int main() {
    ladder::BoundedQueue queue(2);
    std::thread producer([&queue] {
        for (int i = 1; i <= 5; ++i) {
            queue.push(i);
        }
        queue.close();
    });

    while (const auto value = queue.pop()) {
        std::printf("consumed %d\n", *value);
    }
    producer.join();
    return 0;
}
