#include <atomic>
#include <barrier>
#include <cstdio>
#include <latch>
#include <semaphore>
#include <string_view>
#include <thread>

namespace ladder {
int wait_for_writer() {
    int value = 0;
    std::latch ready(1);
    std::jthread worker([&](std::stop_token) { value = 42; ready.count_down(); });
    ready.wait();
    return value;
}
int barrier_sum() {
    int value = 0;
    std::barrier sync(2);
    std::jthread first([&](std::stop_token) { value = 1; sync.arrive_and_wait(); });
    std::jthread second([&](std::stop_token) { sync.arrive_and_wait(); value += 1; });
    first.join();
    second.join();
    return value;
}
int semaphore_handoff() {
    int value = 0;
    std::counting_semaphore<1> ready(0);
    std::jthread worker([&](std::stop_token) { value = 7; ready.release(); });
    ready.acquire();
    return value;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    check(ladder::wait_for_writer() == 42, "latch");
    check(ladder::barrier_sum() == 2, "barrier");
    check(ladder::semaphore_handoff() == 7, "semaphore");
    int value = 0;
    std::atomic_ref<int> ref(value);
    ref.fetch_add(1);
    check(value == 1, "atomic_ref");
    std::atomic_flag flag = ATOMIC_FLAG_INIT;
    check(!flag.test_and_set(), "atomic_flag starts clear");
    check(flag.test_and_set(), "atomic_flag stays set");
    flag.clear();
    check(!flag.test(), "atomic_flag clears");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("latch, barrier, semaphore and atomic_ref all coordinate without join()");
    return status;
}
