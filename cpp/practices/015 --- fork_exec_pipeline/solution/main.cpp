/// @file
/// Build a pipe and fork/exec pipeline: the parent feeds stdin to `tr a-z A-Z`
/// and reads its uppercase output through a second pipe, then reaps the child.
#include <cassert>
#include <cerrno>
#include <cstring>
#include <stdexcept>
#include <string>
#include <sys/wait.h>
#include <unistd.h>
#include <vector>

namespace ladder {

namespace {

void write_all(int fd, const std::string& data) {
    std::size_t sent = 0;
    while (sent < data.size()) {
        const ssize_t n = ::write(fd, data.data() + sent, data.size() - sent);
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            throw std::runtime_error(std::string("write: ") + std::strerror(errno));
        }
        sent += static_cast<std::size_t>(n);
    }
}

std::string read_all(int fd) {
    std::string out;
    char buffer[4096];
    for (;;) {
        const ssize_t n = ::read(fd, buffer, sizeof(buffer));
        if (n == 0) {
            break;
        }
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            throw std::runtime_error(std::string("read: ") + std::strerror(errno));
        }
        out.append(buffer, static_cast<std::size_t>(n));
    }
    return out;
}

}  // namespace

/// Fork a child that execs `argv[0]` with stdin/stdout wired to pipes, feed it
/// `input`, and return everything it writes to stdout.
std::string run_filter(const std::string& input, const std::vector<std::string>& argv) {
    if (argv.empty()) {
        throw std::invalid_argument("argv must not be empty");
    }
    int in_pipe[2];
    int out_pipe[2];
    if (::pipe(in_pipe) != 0) {
        throw std::runtime_error(std::string("pipe: ") + std::strerror(errno));
    }
    if (::pipe(out_pipe) != 0) {
        const int error = errno;
        ::close(in_pipe[0]);
        ::close(in_pipe[1]);
        throw std::runtime_error(std::string("pipe: ") + std::strerror(error));
    }

    const pid_t pid = ::fork();
    if (pid < 0) {
        const int error = errno;
        for (int fd : {in_pipe[0], in_pipe[1], out_pipe[0], out_pipe[1]}) {
            ::close(fd);
        }
        throw std::runtime_error(std::string("fork: ") + std::strerror(error));
    }

    if (pid == 0) {
        // Child: stdin from in_pipe, stdout to out_pipe, stderr left alone.
        ::dup2(in_pipe[0], STDIN_FILENO);
        ::dup2(out_pipe[1], STDOUT_FILENO);
        ::close(in_pipe[0]);
        ::close(in_pipe[1]);
        ::close(out_pipe[0]);
        ::close(out_pipe[1]);

        std::vector<char*> args;
        for (const auto& arg : argv) {
            args.push_back(const_cast<char*>(arg.c_str()));
        }
        args.push_back(nullptr);
        ::execvp(args[0], args.data());
        ::_exit(127);  // exec failed: do not run parent code after fork
    }

    // Parent: close the ends the child owns.
    ::close(in_pipe[0]);
    ::close(out_pipe[1]);

    write_all(in_pipe[1], input);
    ::close(in_pipe[1]);  // EOF for the child

    std::string output = read_all(out_pipe[0]);
    ::close(out_pipe[0]);

    int status = 0;
    while (::waitpid(pid, &status, 0) < 0) {
        if (errno != EINTR) {
            throw std::runtime_error(std::string("waitpid: ") + std::strerror(errno));
        }
    }
    if (!WIFEXITED(status) || WEXITSTATUS(status) != 0) {
        throw std::runtime_error("child process failed");
    }
    return output;
}

}  // namespace ladder

int main() {
    const std::string input = "hello, world\nmixed 123 abc\n";
    const std::string output = ladder::run_filter(input, {"tr", "a-z", "A-Z"});
    assert(output == "HELLO, WORLD\nMIXED 123 ABC\n");

    assert(ladder::run_filter("", {"tr", "a-z", "A-Z"}).empty());

    bool threw = false;
    try {
        (void)ladder::run_filter("x", {"/nonexistent/ladder_filter"});
    } catch (const std::runtime_error&) {
        threw = true;
    }
    assert(threw);
    return 0;
}