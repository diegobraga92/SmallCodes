/// @file
/// POSIX signals: install/restore a handler with sigaction, block and inspect
/// pending signals with sigprocmask/sigpending, and wait with sigtimedwait.
#include <cassert>
#include <cerrno>
#include <csignal>
#include <cstring>
#include <stdexcept>
#include <string>

namespace ladder {

namespace {
volatile sig_atomic_t g_delivered = 0;

extern "C" void record_signal(int) { g_delivered = g_delivered + 1; }
}  // namespace

/// Installs a counting handler for `signo` and restores the previous action on
/// destruction. Tests must not rely on global handlers running concurrently.
class SignalCounter {
public:
    explicit SignalCounter(int signo) : signo_(signo) {
        g_delivered = 0;
        struct sigaction action {};
        action.sa_handler = &record_signal;
        ::sigemptyset(&action.sa_mask);
        action.sa_flags = SA_RESTART;
        if (::sigaction(signo_, &action, &previous_) != 0) {
            throw std::runtime_error(std::string("sigaction: ") + std::strerror(errno));
        }
    }

    ~SignalCounter() { ::sigaction(signo_, &previous_, nullptr); }

    SignalCounter(const SignalCounter&) = delete;
    SignalCounter& operator=(const SignalCounter&) = delete;

    [[nodiscard]] int delivered() const noexcept { return g_delivered; }

private:
    int signo_;
    struct sigaction previous_ {};
};

/// Block `signo` in the current thread and return the previous mask.
sigset_t block_signal(int signo) {
    sigset_t set;
    sigset_t previous;
    ::sigemptyset(&set);
    ::sigaddset(&set, signo);
    if (::sigprocmask(SIG_BLOCK, &set, &previous) != 0) {
        throw std::runtime_error("sigprocmask failed");
    }
    return previous;
}

void restore_mask(const sigset_t& previous) {
    if (::sigprocmask(SIG_SETMASK, &previous, nullptr) != 0) {
        throw std::runtime_error("sigprocmask restore failed");
    }
}

}  // namespace ladder

int main() {
    ladder::SignalCounter counter(SIGUSR1);
    assert(counter.delivered() == 0);

    // Blocked signal: raise() leaves it pending and the handler does not run.
    const sigset_t previous = ladder::block_signal(SIGUSR1);
    assert(::raise(SIGUSR1) == 0);

    sigset_t pending;
    assert(::sigpending(&pending) == 0);
    assert(::sigismember(&pending, SIGUSR1) == 1);
    assert(counter.delivered() == 0);

    // sigtimedwait consumes the pending signal without running the handler.
    const struct timespec zero {0, 0};
    const int consumed = ::sigtimedwait(&pending, nullptr, &zero);
    assert(consumed == SIGUSR1);
    assert(counter.delivered() == 0);

    // Unblocking delivers a newly raised signal to the handler.
    ladder::restore_mask(previous);
    assert(::raise(SIGUSR1) == 0);
    assert(counter.delivered() == 1);
    assert(::raise(SIGUSR1) == 0);
    assert(counter.delivered() == 2);

    // Unblocked sigtimedwait with a zero timeout returns -1/EAGAIN when no
    // signal is pending: a non-blocking timeout probe.
    const struct timespec probe {0, 0};
    assert(::sigtimedwait(&pending, nullptr, &probe) == -1);
    assert(errno == EAGAIN);

    return 0;
}