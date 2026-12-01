/// @file
/// RAII for a POSIX file descriptor: one object owns one `int`, closes it exactly once, and
/// cannot be copied -- because two owners of one descriptor is the bug, not the feature.
///
/// What this item pins down:
///
/// * **Acquisition is construction, release is destruction.** No `open`/`close` pairs to
///   forget, and every early `return` (or exception) in between still closes the handle.
/// * **Move-only, and a moved-from object is inert.** `fd_ == -1` means "no handle", so
///   `close()` on a moved-from or twice-closed object is a no-op rather than `EBADF`.
/// * **Errors are values, not exceptions.** `open` returns `std::optional<File>`; a failed
///   `open` must not leave a half-built object behind, which is why the constructor that
///   takes a descriptor is the only one and it is `explicit`.
/// * **Ownership is observable.** `live_handles()` counts open descriptors, so the tests can
///   assert "no descriptor leaked" instead of hoping.

#include <cerrno>
#include <cstddef>
#include <cstdio>
#include <filesystem>
#include <optional>
#include <string>
#include <string_view>
#include <utility>

#include <fcntl.h>
#include <unistd.h>

namespace ladder {

/// An owned file descriptor.
class File {
public:
    /// How to open the file.
    enum class Mode { Read, Write, Append };

    /// Opens `path`, or returns `std::nullopt` if the call failed (see `errno`).
    static std::optional<File> open(const std::filesystem::path& path, Mode mode);

    /// An empty handle (owns nothing).
    File() noexcept = default;

    /// Takes ownership of an already-open descriptor.
    explicit File(int descriptor) noexcept : descriptor_(descriptor) {
        if (descriptor_ >= 0) {
            ++live_;
        }
    }

    /// Closes the descriptor if this object still owns one.
    ~File() { close(); }

    File(const File&) = delete;
    File& operator=(const File&) = delete;

    /// Transfers ownership and leaves `other` empty.
    ///
    /// why count-neutral: a move changes *which object* owns the descriptor, not how many
    /// are open. Incrementing here (as the descriptor constructor does) double-counts and
    /// made every "exactly one handle" assertion fail -- the bug this counter exists to
    /// catch, and it caught it on the first run.
    File(File&& other) noexcept : descriptor_(std::exchange(other.descriptor_, -1)) {}

    /// Closes what this object holds, then takes `other`'s descriptor.
    File& operator=(File&& other) noexcept {
        // why: without the self-check the `close()` below would shut the descriptor we are
        // about to steal, and `other` would keep a number that no longer refers to a file.
        if (this != &other) {
            close();
            descriptor_ = std::exchange(other.descriptor_, -1);
        }
        return *this;
    }

    /// Closes the descriptor. Idempotent, and safe to call on a moved-from object.
    void close() noexcept {
        if (descriptor_ >= 0) {
            // why: the return value is deliberately ignored -- after `close` returns there is
            // nothing left to retry, and reporting it would need a second error channel.
            ::close(descriptor_);
            descriptor_ = -1;
            --live_;
        }
    }

    /// Whether this object owns a descriptor.
    [[nodiscard]] bool is_open() const noexcept { return descriptor_ >= 0; }

    /// The raw descriptor, or `-1`.
    [[nodiscard]] int descriptor() const noexcept { return descriptor_; }

    /// Writes all of `data`, looping over short writes and `EINTR`.
    ///
    /// why: a single `write` may write less than asked; treating it as complete is the
    /// classic truncated-file bug.
    bool write_all(std::string_view data) const {
        std::size_t written = 0;
        while (written < data.size()) {
            const ssize_t count =
                ::write(descriptor_, data.data() + written, data.size() - written);
            if (count < 0) {
                if (errno == EINTR) {
                    continue;
                }
                return false;
            }
            written += static_cast<std::size_t>(count);
        }
        return true;
    }

    /// Reads until end of file.
    std::string read_all() const {
        std::string out;
        char buffer[4096];
        while (true) {
            const ssize_t count = ::read(descriptor_, buffer, sizeof buffer);
            if (count < 0) {
                if (errno == EINTR) {
                    continue;
                }
                break;
            }
            if (count == 0) {
                break;
            }
            out.append(buffer, static_cast<std::size_t>(count));
        }
        return out;
    }

    /// Open descriptors right now -- the leak detector.
    static int live_handles() noexcept { return live_; }

private:
    int descriptor_ = -1;
    static inline int live_ = 0;
};

std::optional<File> File::open(const std::filesystem::path& path, Mode mode) {
    int flags = O_RDONLY;
    switch (mode) {
        case Mode::Read:
            flags = O_RDONLY;
            break;
        case Mode::Write:
            flags = O_WRONLY | O_CREAT | O_TRUNC;
            break;
        case Mode::Append:
            flags = O_WRONLY | O_CREAT | O_APPEND;
            break;
    }

    // why: 0644 is spelled out. Relying on the caller's umask would let a library create
    // world-writable files on a permissive system.
    const int descriptor = ::open(path.c_str(), flags, 0644);
    if (descriptor < 0) {
        return std::nullopt;
    }
    return File(descriptor);
}

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the suite.
void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

// Ownership is the contract: one owner, so no copying, and a move that cannot throw.
static_assert(!std::is_copy_constructible_v<ladder::File>);
static_assert(!std::is_copy_assignable_v<ladder::File>);
static_assert(std::is_nothrow_move_constructible_v<ladder::File>);
static_assert(std::is_nothrow_move_assignable_v<ladder::File>);

/// A scratch file under the system temp directory, removed on destruction (even on failure).
struct ScratchFile {
    std::filesystem::path path;

    explicit ScratchFile(std::string_view name)
        : path(std::filesystem::temp_directory_path() / name) {
        std::error_code ignored;
        std::filesystem::remove(path, ignored);
    }
    ~ScratchFile() {
        std::error_code ignored;
        std::filesystem::remove(path, ignored);
    }
    ScratchFile(const ScratchFile&) = delete;
    ScratchFile& operator=(const ScratchFile&) = delete;
};

void test_open_missing_file_returns_nullopt() {
    const auto path = std::filesystem::temp_directory_path() / "ladder_002_missing.txt";
    std::error_code ignored;
    std::filesystem::remove(path, ignored);

    const auto file = ladder::File::open(path, ladder::File::Mode::Read);
    check(!file.has_value(), "a missing file must not open for reading");
    check_eq(ladder::File::live_handles(), 0, "a failed open owns no descriptor");
}

void test_destructor_closes_the_handle() {
    ScratchFile scratch("ladder_002_dtor.txt");
    {
        auto file = ladder::File::open(scratch.path, ladder::File::Mode::Write);
        check(file.has_value(), "the file opens for writing");
        check_eq(ladder::File::live_handles(), 1, "exactly one descriptor is owned");
        check(file->write_all("hello"), "the write succeeds");
    }
    check_eq(ladder::File::live_handles(), 0, "the destructor closed the descriptor");
}

void test_round_trip_through_the_filesystem() {
    ScratchFile scratch("ladder_002_round_trip.txt");
    const std::string text = "first line\nsecond line\n";
    {
        auto writer = ladder::File::open(scratch.path, ladder::File::Mode::Write);
        check(writer.has_value(), "opened for writing");
        check(writer->write_all(text), "wrote the text");
    }
    auto reader = ladder::File::open(scratch.path, ladder::File::Mode::Read);
    check(reader.has_value(), "reopened for reading");
    check_eq(reader->read_all(), text, "the bytes round-trip unchanged");
}

void test_append_mode_keeps_existing_bytes() {
    ScratchFile scratch("ladder_002_append.txt");
    {
        auto file = ladder::File::open(scratch.path, ladder::File::Mode::Write);
        check(file.has_value(), "opened for writing");
        check(file->write_all("one\n"), "first write");
    }
    {
        auto file = ladder::File::open(scratch.path, ladder::File::Mode::Append);
        check(file.has_value(), "opened for appending");
        check(file->write_all("two\n"), "second write");
    }
    auto reader = ladder::File::open(scratch.path, ladder::File::Mode::Read);
    check_eq(reader->read_all(), std::string("one\ntwo\n"), "append must not truncate");
}

void test_move_transfers_ownership() {
    ScratchFile scratch("ladder_002_move.txt");
    auto source = ladder::File::open(scratch.path, ladder::File::Mode::Write);
    check(source.has_value(), "opened");
    const int descriptor = source->descriptor();

    ladder::File moved = std::move(*source);
    check_eq(moved.descriptor(), descriptor, "the move keeps the descriptor");
    check(!source->is_open(), "the moved-from object owns nothing");
    check_eq(ladder::File::live_handles(), 1, "a move neither opens nor closes");
}

void test_move_assignment_closes_the_previous_handle() {
    ScratchFile first("ladder_002_assign_a.txt");
    ScratchFile second("ladder_002_assign_b.txt");
    auto a = ladder::File::open(first.path, ladder::File::Mode::Write);
    auto b = ladder::File::open(second.path, ladder::File::Mode::Write);
    check(a.has_value() && b.has_value(), "both files opened");
    check_eq(ladder::File::live_handles(), 2, "two descriptors are owned");

    *a = std::move(*b);
    check_eq(ladder::File::live_handles(), 1, "the target closed its old descriptor");
    check(!b->is_open(), "the move-assignment source is empty");
}

void test_close_is_idempotent() {
    ScratchFile scratch("ladder_002_close.txt");
    auto file = ladder::File::open(scratch.path, ladder::File::Mode::Write);
    check(file.has_value(), "opened");

    file->close();
    file->close();  // must be a no-op, not `EBADF` and not a double count
    check(!file->is_open(), "the handle stays closed");
    check_eq(ladder::File::live_handles(), 0, "closing twice must not double count");
}

int run_tests() {
    const int before = ladder::File::live_handles();
    test_open_missing_file_returns_nullopt();
    test_destructor_closes_the_handle();
    test_round_trip_through_the_filesystem();
    test_append_mode_keeps_existing_bytes();
    test_move_transfers_ownership();
    test_move_assignment_closes_the_previous_handle();
    test_close_is_idempotent();
    check_eq(ladder::File::live_handles(), before, "the suite leaks no descriptor");
    return failures == 0 ? 0 : 1;
}

}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run_tests();

    if (selftest) {
        std::printf("%s: %d failure(s)\n", status == 0 ? "ok" : "FAILED", failures);
        return status;
    }

    ScratchFile scratch("ladder_002_demo.txt");
    if (auto file = ladder::File::open(scratch.path, ladder::File::Mode::Write)) {
        file->write_all("written by the RAII demo\n");
        std::printf("open handles while writing: %d\n", ladder::File::live_handles());
    }
    std::printf("open handles after the scope: %d\n", ladder::File::live_handles());
    return status;
}
