/// @file
/// A single-threaded poll() echo server: one event loop accepts clients and
/// echoes data back, without blocking on any one connection.
#include <arpa/inet.h>
#include <atomic>
#include <cassert>
#include <cerrno>
#include <chrono>
#include <cstring>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <stdexcept>
#include <string>
#include <sys/socket.h>
#include <thread>
#include <unistd.h>
#include <vector>

namespace ladder {

class EchoServer {
public:
    EchoServer() {
        listen_fd_ = ::socket(AF_INET, SOCK_STREAM, 0);
        if (listen_fd_ < 0) {
            throw std::runtime_error("socket failed");
        }
        int yes = 1;
        ::setsockopt(listen_fd_, SOL_SOCKET, SO_REUSEADDR, &yes, sizeof(yes));

        sockaddr_in address {};
        address.sin_family = AF_INET;
        address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        address.sin_port = 0;  // kernel picks a free port
        if (::bind(listen_fd_, reinterpret_cast<sockaddr*>(&address), sizeof(address)) != 0 ||
            ::listen(listen_fd_, 16) != 0) {
            ::close(listen_fd_);
            throw std::runtime_error("bind/listen failed");
        }

        socklen_t length = sizeof(address);
        ::getsockname(listen_fd_, reinterpret_cast<sockaddr*>(&address), &length);
        port_ = ntohs(address.sin_port);

        const int flags = ::fcntl(listen_fd_, F_GETFL, 0);
        ::fcntl(listen_fd_, F_SETFL, flags | O_NONBLOCK);
    }

    ~EchoServer() {
        for (int client : clients_) {
            ::close(client);
        }
        ::close(listen_fd_);
    }

    EchoServer(const EchoServer&) = delete;
    EchoServer& operator=(const EchoServer&) = delete;

    [[nodiscard]] std::uint16_t port() const noexcept { return port_; }

    /// Run until `stop` becomes true. Poll timeout keeps shutdown responsive.
    void serve(const std::atomic<bool>& stop) {
        while (!stop.load()) {
            std::vector<pollfd> fds;
            fds.push_back(pollfd {listen_fd_, POLLIN, 0});
            for (int client : clients_) {
                fds.push_back(pollfd {client, POLLIN, 0});
            }

            const int ready = ::poll(fds.data(), fds.size(), 50);
            if (ready < 0) {
                if (errno == EINTR) {
                    continue;
                }
                break;
            }
            if (ready == 0) {
                continue;
            }

            if (fds[0].revents & POLLIN) {
                accept_clients();
            }

            // Reverse iteration allows erase/pop while walking clients.
            for (std::size_t i = fds.size(); i-- > 1;) {
                if (fds[i].revents == 0) {
                    continue;
                }
                const int client = fds[i].fd;
                if (fds[i].revents & (POLLIN | POLLHUP | POLLERR)) {
                    if (!echo_once(client, fds[i].revents)) {
                        drop_client(client);
                    }
                }
            }
        }
    }

private:
    void accept_clients() {
        for (;;) {
            const int client = ::accept(listen_fd_, nullptr, nullptr);
            if (client < 0) {
                break;  // EAGAIN when the accept queue is drained
            }
            clients_.push_back(client);
        }
    }

    /// Returns false when the client should be closed.
    bool echo_once(int client, short revents) {
        if (revents & (POLLERR | POLLHUP)) {
            return false;
        }
        char buffer[4096];
        const ssize_t n = ::recv(client, buffer, sizeof(buffer), 0);
        if (n <= 0) {
            return false;
        }
        std::size_t sent = 0;
        while (sent < static_cast<std::size_t>(n)) {
            const ssize_t w = ::send(client, buffer + sent, static_cast<std::size_t>(n) - sent, 0);
            if (w < 0) {
                if (errno == EINTR) {
                    continue;
                }
                return false;
            }
            sent += static_cast<std::size_t>(w);
        }
        return true;
    }

    void drop_client(int client) {
        for (auto it = clients_.begin(); it != clients_.end(); ++it) {
            if (*it == client) {
                clients_.erase(it);
                break;
            }
        }
        ::close(client);
    }

    int listen_fd_ = -1;
    std::uint16_t port_ = 0;
    std::vector<int> clients_;
};

}  // namespace ladder
namespace {

int connect_to(std::uint16_t port) {
    const int fd = ::socket(AF_INET, SOCK_STREAM, 0);
    assert(fd >= 0);
    sockaddr_in address {};
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    address.sin_port = htons(port);
    assert(::connect(fd, reinterpret_cast<sockaddr*>(&address), sizeof(address)) == 0);
    return fd;
}

std::string round_trip(int fd, const std::string& message) {
    assert(::send(fd, message.data(), message.size(), 0) == static_cast<ssize_t>(message.size()));
    std::string reply;
    while (reply.size() < message.size()) {
        char buffer[256];
        const ssize_t n = ::recv(fd, buffer, sizeof(buffer), 0);
        if (n <= 0) {
            break;
        }
        reply.append(buffer, static_cast<std::size_t>(n));
    }
    return reply;
}

}  // namespace

int main() {
    ladder::EchoServer server;
    assert(server.port() != 0);
    std::atomic<bool> stop {false};
    std::thread loop([&] { server.serve(stop); });

    const int first = connect_to(server.port());
    const int second = connect_to(server.port());
    assert(round_trip(first, "hello") == "hello");
    assert(round_trip(second, "world!") == "world!");
    assert(round_trip(first, "again") == "again");
    ::close(first);
    ::close(second);

    // Give the server a poll tick to observe the closed clients.
    std::this_thread::sleep_for(std::chrono::milliseconds(120));
    stop.store(true);
    loop.join();
    return 0;
}
