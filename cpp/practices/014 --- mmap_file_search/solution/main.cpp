/// @file
/// Search a file without copying it into user memory: `open` + `fstat` + `mmap`
/// read-only, then walk the mapped bytes and unmap before returning.
#include <algorithm>
#include <cassert>
#include <cerrno>
#include <cstring>
#include <fcntl.h>
#include <stdexcept>
#include <string>
#include <string_view>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

namespace ladder {

namespace {

class MappedFile {
public:
    explicit MappedFile(const std::string& path) {
        fd_ = ::open(path.c_str(), O_RDONLY);
        if (fd_ < 0) {
            throw std::runtime_error(std::string("open: ") + std::strerror(errno));
        }
        struct stat st {};
        if (::fstat(fd_, &st) != 0) {
            const int error = errno;
            ::close(fd_);
            throw std::runtime_error(std::string("fstat: ") + std::strerror(error));
        }
        size_ = static_cast<std::size_t>(st.st_size);
        if (size_ == 0) {
            return;  // mmap of a zero-length file is invalid on POSIX
        }
        void* mapped = ::mmap(nullptr, size_, PROT_READ, MAP_PRIVATE, fd_, 0);
        if (mapped == MAP_FAILED) {
            const int error = errno;
            ::close(fd_);
            throw std::runtime_error(std::string("mmap: ") + std::strerror(error));
        }
        data_ = static_cast<const char*>(mapped);
    }

    ~MappedFile() {
        if (data_) {
            ::munmap(const_cast<char*>(data_), size_);
        }
        if (fd_ >= 0) {
            ::close(fd_);
        }
    }

    MappedFile(const MappedFile&) = delete;
    MappedFile& operator=(const MappedFile&) = delete;

    [[nodiscard]] const char* data() const noexcept { return data_; }
    [[nodiscard]] std::size_t size() const noexcept { return size_; }

private:
    int fd_ = -1;
    const char* data_ = nullptr;
    std::size_t size_ = 0;
};

}  // namespace

std::size_t count_byte(const std::string& path, char needle) {
    MappedFile file(path);
    return static_cast<std::size_t>(std::count(file.data(), file.data() + file.size(), needle));
}

std::size_t count_pattern(const std::string& path, std::string_view pattern) {
    MappedFile file(path);
    if (pattern.empty() || pattern.size() > file.size()) {
        return 0;
    }
    std::size_t count = 0;
    const char* end = file.data() + file.size();
    const char* cursor = file.data();
    while (cursor + pattern.size() <= end) {
        const char* found = std::search(cursor, end, pattern.begin(), pattern.end());
        if (found == end) {
            break;
        }
        ++count;
        cursor = found + pattern.size();  // non-overlapping matches
    }
    return count;
}

}  // namespace ladder

namespace {

void write_file(const std::string& path, const std::string& data) {
    const int fd = ::open(path.c_str(), O_WRONLY | O_CREAT | O_TRUNC, 0644);
    assert(fd >= 0);
    assert(::write(fd, data.data(), data.size()) == static_cast<ssize_t>(data.size()));
    ::close(fd);
}

}  // namespace

int main() {
    const std::string path = "/tmp/ladder_mmap_search_" + std::to_string(::getpid()) + ".txt";
    write_file(path, "hello world, hello mmap\n");

    assert(ladder::count_byte(path, 'l') == 5);
    assert(ladder::count_pattern(path, "hello") == 2);
    assert(ladder::count_pattern(path, "mmap") == 1);
    assert(ladder::count_pattern(path, "missing") == 0);
    assert(ladder::count_pattern(path, "") == 0);

    // An empty file must not call mmap (EINVAL) and must return zero.
    const std::string empty = "/tmp/ladder_mmap_empty_" + std::to_string(::getpid());
    write_file(empty, "");
    assert(ladder::count_byte(empty, 'a') == 0);
    assert(ladder::count_pattern(empty, "a") == 0);

    bool threw = false;
    try {
        (void)ladder::count_byte("/tmp/does_not_exist_ladder", 'a');
    } catch (const std::runtime_error&) {
        threw = true;
    }
    assert(threw);

    ::unlink(path.c_str());
    ::unlink(empty.c_str());
    return 0;
}