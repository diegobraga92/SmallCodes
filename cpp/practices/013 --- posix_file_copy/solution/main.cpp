/// @file
/// Copy a file with the POSIX API: open/fstat/read/write/close, EINTR-safe
/// loops, partial-write handling, and cleanup of an incomplete destination.
#include <cassert>
#include <cerrno>
#include <cstring>
#include <fcntl.h>
#include <stdexcept>
#include <string>
#include <sys/stat.h>
#include <unistd.h>

namespace ladder {

namespace {

void write_all(int fd, const char* data, std::size_t size) {
    std::size_t written = 0;
    while (written < size) {
        const ssize_t n = ::write(fd, data + written, size - written);
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            throw std::runtime_error(std::string("write: ") + std::strerror(errno));
        }
        written += static_cast<std::size_t>(n);
    }
}

}  // namespace

/// Copy `source` to `destination`, preserving permission bits. On failure the
/// partially written destination is unlinked before the exception propagates.
void copy_file(const std::string& source, const std::string& destination) {
    const int in = ::open(source.c_str(), O_RDONLY);
    if (in < 0) {
        throw std::runtime_error(std::string("open source: ") + std::strerror(errno));
    }

    struct stat st {};
    if (::fstat(in, &st) != 0) {
        const int error = errno;
        ::close(in);
        throw std::runtime_error(std::string("fstat: ") + std::strerror(error));
    }

    const int out = ::open(destination.c_str(), O_WRONLY | O_CREAT | O_TRUNC,
                           st.st_mode & 0777);
    if (out < 0) {
        const int error = errno;
        ::close(in);
        throw std::runtime_error(std::string("open destination: ") + std::strerror(error));
    }

    bool ok = false;
    try {
        char buffer[64 * 1024];
        for (;;) {
            const ssize_t n = ::read(in, buffer, sizeof(buffer));
            if (n == 0) {
                break;
            }
            if (n < 0) {
                if (errno == EINTR) {
                    continue;
                }
                throw std::runtime_error(std::string("read: ") + std::strerror(errno));
            }
            write_all(out, buffer, static_cast<std::size_t>(n));
        }
        ok = true;
    } catch (...) {
        ::unlink(destination.c_str());
        ::close(in);
        ::close(out);
        throw;
    }

    const int close_in = ::close(in);
    const int close_out = ::close(out);
    if (ok && (close_in != 0 || close_out != 0)) {
        throw std::runtime_error("close failed");
    }
}

}  // namespace ladder

namespace {

std::string read_file(const std::string& path) {
    const int fd = ::open(path.c_str(), O_RDONLY);
    if (fd < 0) {
        throw std::runtime_error("open failed");
    }
    std::string out;
    char buffer[4096];
    ssize_t n;
    while ((n = ::read(fd, buffer, sizeof(buffer))) > 0) {
        out.append(buffer, static_cast<std::size_t>(n));
    }
    ::close(fd);
    return out;
}

void write_file(const std::string& path, const std::string& data) {
    const int fd = ::open(path.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (fd < 0) {
        throw std::runtime_error("open failed");
    }
    ladder::write_all(fd, data.data(), data.size());
    ::close(fd);
}

}  // namespace

int main() {
    const std::string base = "/tmp/ladder_posix_copy_" + std::to_string(::getpid());
    const std::string source = base + "_src.txt";
    const std::string destination = base + "_dst.txt";

    // Larger than one read buffer to exercise the loop.
    std::string payload;
    payload.reserve(150'000);
    for (int i = 0; i < 150'000; ++i) {
        payload.push_back(static_cast<char>('a' + (i % 26)));
    }
    write_file(source, payload);

    ladder::copy_file(source, destination);
    const std::string copied = read_file(destination);
    assert(copied == payload);

    // Overwriting an existing destination works.
    ladder::copy_file(source, destination);
    assert(read_file(destination) == payload);

    // Missing source throws.
    bool threw = false;
    try {
        ladder::copy_file(base + "_missing.txt", destination);
    } catch (const std::runtime_error&) {
        threw = true;
    }
    assert(threw);

    ::unlink(source.c_str());
    ::unlink(destination.c_str());
    return 0;
}