#include <chrono>
#include <fstream>
#include <future>
#include <iostream>
#include <string_view>
#include <thread>

struct FileStats {
    size_t charCount = 0;
};

FileStats countChar(std::string_view path) {
    std::ifstream infile{std::string(path)};
    if (!infile) {return {0};}

    size_t count = 0;
    char c;
    while (infile.get(c)) ++count;

    return {count};
}

// `main.rs` declares `extern "C" fn run_worker()` and links this file as
// `libexample`. The `extern "C"` is what stops C++ name mangling -- without it
// the symbol is `_Z10run_workerv` and the link fails with "undefined symbol:
// run_worker", which is exactly what happened before this line existed.
extern "C" void run_worker() {
    // `std::async` does the count, a detached thread does the reporting, so the
    // call returns long before the work is finished: the caller has no handle to
    // wait on and no way to know when the output is complete. That lifetime
    // problem is the point of the sketch -- `main.rs` papers over it with a
    // five-second sleep, which is precisely what a real binding must not do.
    std::future<FileStats> stats =
        std::async(countChar, std::string_view{"example.cpp"});
    std::thread reporter([count = stats.get().charCount] {
        std::this_thread::sleep_for(std::chrono::seconds(2));
        std::cout << "File processed. Char count: " << count << '\n';
    });
    reporter.detach();
}

#ifdef STANDALONE
int main(int argc, char* argv[]) {
    if (argc != 3) {
        return 1;
    }

    std::string_view in_file = argv[1];
    std::string_view out_file = argv[2];

    std::future<FileStats> f = std::async(countChar, in_file);

    auto stats = f.get();

    std::thread t([stats, out_file]() {
        std::ofstream outfile{std::string(out_file)};
        if (!outfile) return;

        outfile << "File processed. Char count: " << stats.charCount;
    });

    t.join();

    return 0;
}
#endif  // STANDALONE