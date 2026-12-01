#include <cstdio>
#include <string>
#include <string_view>
#include <typeinfo>

namespace ladder {
struct Named {
    virtual ~Named() = default;
    virtual std::string name() const = 0;
};
struct Sized {
    virtual ~Sized() = default;
    virtual int size() const = 0;
};
class Label final : public Named, public Sized {
public:
    std::string name() const override { return "label"; }
    int size() const override { return 12; }
};
struct Base {
    virtual ~Base() = default;
    int id{7};
};
struct Left : virtual Base {};
struct Right : virtual Base {};
struct Diamond final : Left, Right {};
}  // namespace ladder

namespace {
int failures = 0;
void check(bool ok, std::string_view what) {
    if (!ok) { std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data()); ++failures; }
}
void tests() {
    ladder::Label label;
    ladder::Named& named = label;
    check(named.name() == "label", "first base");
    auto* sized = dynamic_cast<ladder::Sized*>(&named);
    check(sized != nullptr && sized->size() == 12, "cross cast");
    check(std::string(typeid(named).name()).find("Label") != std::string::npos, "typeid");
    ladder::Diamond diamond;
    ladder::Base& base = diamond;
    check(base.id == 7, "virtual base is unambiguous");
}
int run() { tests(); return failures == 0 ? 0 : 1; }
}  // namespace

int main(int argc, char** argv) {
    const bool selftest = argc > 1 && std::string_view(argv[1]) == "--selftest";
    const int status = run();
    if (selftest) { std::printf("%s: %d failure(s)\n", status ? "FAILED" : "ok", failures); return status; }
    std::puts("cross-cast Named* to Sized*; diamond has one Base");
    return status;
}
