#include <cstdio>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

namespace ladder {
class Engine {
public:
    Engine();
    ~Engine();
    Engine(Engine&&) noexcept;
    Engine& operator=(Engine&&) noexcept;
    Engine(const Engine&) = delete;
    Engine& operator=(const Engine&) = delete;
    int run(int input) const;
private:
    struct Impl;
    std::unique_ptr<Impl> impl_;
};

class Task {
public:
    virtual ~Task() = default;
    std::string execute() const {
        validate();
        return run();
    }
private:
    virtual void validate() const = 0;
    virtual std::string run() const = 0;
};

template <class Derived>
struct Counted {
    static inline int live = 0;
    Counted() { ++live; }
    Counted(const Counted&) { ++live; }
    Counted& operator=(const Counted&) = default;
    ~Counted() { --live; }
};
struct Widget : Counted<Widget> {
    int value{};
};
}  // namespace ladder

struct ladder::Engine::Impl {
    int offset = 3;
};

namespace ladder {
Engine::Engine() : impl_(std::make_unique<Impl>()) {}
Engine::~Engine() = default;
Engine::Engine(Engine&&) noexcept = default;
Engine& Engine::operator=(Engine&&) noexcept = default;
int Engine::run(int input) const { return input + impl_->offset; }
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
class PositiveTask final : public ladder::Task {
public:
    explicit PositiveTask(int value) : value_(value) {}
private:
    void validate() const override {
        if (value_ <= 0) throw std::invalid_argument("positive only");
    }
    std::string run() const override { return std::to_string(value_); }
    int value_;
};
void tests() {
    ladder::Engine engine;
    check(engine.run(4) == 7, "pimpl");
    check(PositiveTask{5}.execute() == "5", "nvi success");
    bool threw = false;
    try { (void)PositiveTask{0}.execute(); } catch (const std::invalid_argument&) { threw = true; }
    check(threw, "nvi validation");
    check(ladder::Widget::live == 0, "crtp initial");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("pimpl adds 3; NVI validates before running; CRTP counts instances");
    return status;
}
