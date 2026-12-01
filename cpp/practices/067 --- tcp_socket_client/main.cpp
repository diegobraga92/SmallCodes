#include <cstdint>
#include <cstdio>
#include <cstring>
#include <optional>
#include <string>
#include <string_view>
#include <unistd.h>
#include <sys/socket.h>

namespace ladder {
bool send_all(int fd, const char* data, std::size_t size) {
    while (size > 0) {
        const ssize_t written = ::send(fd, data, size, 0);
        if (written <= 0) return false;
        data += written;
        size -= static_cast<std::size_t>(written);
    }
    return true;
}
bool recv_all(int fd, char* data, std::size_t size) {
    while (size > 0) {
        const ssize_t got = ::recv(fd, data, size, 0);
        if (got <= 0) return false;
        data += got;
        size -= static_cast<std::size_t>(got);
    }
    return true;
}
bool send_frame(int fd, std::string_view payload) {
    std::uint32_t length = static_cast<std::uint32_t>(payload.size());
    unsigned char header[4] = {
        static_cast<unsigned char>((length >> 24) & 0xff),
        static_cast<unsigned char>((length >> 16) & 0xff),
        static_cast<unsigned char>((length >> 8) & 0xff),
        static_cast<unsigned char>(length & 0xff)};
    return send_all(fd, reinterpret_cast<const char*>(header), 4)
        && send_all(fd, payload.data(), payload.size());
}
std::optional<std::string> recv_frame(int fd) {
    unsigned char header[4];
    if (!recv_all(fd, reinterpret_cast<char*>(header), 4)) return std::nullopt;
    const std::uint32_t length = (std::uint32_t{header[0]} << 24)
        | (std::uint32_t{header[1]} << 16)
        | (std::uint32_t{header[2]} << 8)
        | header[3];
    std::string payload(length, '\0');
    if (length > 0 && !recv_all(fd, payload.data(), length)) return std::nullopt;
    return payload;
}
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    int fds[2];
    if (::socketpair(AF_UNIX, SOCK_STREAM, 0, fds) != 0) {
        check(false, "socketpair");
        return;
    }
    check(ladder::send_frame(fds[0], "hello"), "send");
    auto frame = ladder::recv_frame(fds[1]);
    check(frame.has_value() && *frame == "hello", "receive");
    check(ladder::send_frame(fds[0], ""), "empty send");
    auto empty = ladder::recv_frame(fds[1]);
    check(empty.has_value() && empty->empty(), "empty receive");
    ::close(fds[0]);
    ::close(fds[1]);
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("length-prefixed hello sent over a socketpair");
    return status;
}
