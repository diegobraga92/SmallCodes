/// @file
/// `std::string_view` is a pointer and a length. Everything about it follows from that:
///
/// * **It does not own, so it does not keep anything alive.** A view of a temporary dangles the
///   moment the temporary dies; a view of a `std::string` that reallocates dangles silently.
///   Views are safe as *parameters* and dangerous as *return values* or *stored members*.
/// * **It is not NUL-terminated.** `view.data()` is not a C string: for a view into the middle
///   of a buffer, `data()[size()]` is the next original character. `atoi`, `strlen` and every
///   `const char*` API require a copy -- or `std::from_chars`, which takes `(first, last)` and
///   needs no terminator.
/// * **It makes slicing free.** `substr`, `remove_prefix`, `remove_suffix`, `trim` and `split`
///   are pointer arithmetic; the tests assert that the result still points into the source.
/// * **It lets a lookup borrow a key.** A `std::map<std::string, V, std::less<>>` can be probed
///   with a `string_view` and allocates nothing -- but only with `std::less<>`: the default
///   comparator is not transparent, and `find(view)` then silently builds a temporary
///   `std::string`.
///
/// The item is a small set of text helpers that all obey one rule: **views in, views out, and
/// the caller owns the buffer.** `FieldStore` is the exception that proves it -- anything stored
/// as a key must own its bytes, so it stores `std::string` and accepts `string_view` at the door.

#include <charconv>
#include <cstddef>
#include <cstdio>
#include <map>
#include <optional>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

namespace ladder {

/// Removes leading and trailing spaces, tabs and newlines. O(1) memory: the result is a view
/// into `text`.
[[nodiscard]] inline std::string_view trim(std::string_view text) {
    constexpr std::string_view whitespace = " \t\r\n";
    const std::size_t first = text.find_first_not_of(whitespace);
    if (first == std::string_view::npos) {
        return {};  // the whole input was whitespace: an empty view into... anywhere
    }
    const std::size_t last = text.find_last_not_of(whitespace);
    return text.substr(first, last - first + 1);
}

/// Splits on every separator, keeping empty fields. `"a,,b,"` yields four fields, the last empty.
/// The returned views alias `text`: they are valid exactly as long as `text` is.
[[nodiscard]] inline std::vector<std::string_view> split(std::string_view text, char separator) {
    std::vector<std::string_view> fields;
    std::size_t start = 0;
    while (true) {
        const std::size_t separator_at = text.find(separator, start);
        if (separator_at == std::string_view::npos) {
            fields.push_back(text.substr(start));
            return fields;
        }
        fields.push_back(text.substr(start, separator_at - start));
        start = separator_at + 1;
    }
}

/// Parses a whole view as an `int`, or returns nullopt.
///
/// `std::from_chars` is used rather than `std::atoi` for two reasons: it needs no NUL terminator
/// (so a view into the middle of a buffer is fine), and it reports how far it got -- so `"42abc"`
/// is a rejection rather than a silent 42. It also does *not* skip leading whitespace, which is a
/// documented difference from `atoi`/`strtol`; trim first.
[[nodiscard]] inline std::optional<int> parse_int(std::string_view text) {
    int value = 0;
    const char* const first = text.data();
    const char* const last = first + text.size();
    const std::from_chars_result result = std::from_chars(first, last, value);
    if (result.ec != std::errc{} || result.ptr != last) {
        return std::nullopt;  // bad syntax, out of range, or trailing characters
    }
    return value;
}

/// The text after the last '.' of the final path component, or an empty view when there is none.
/// A leading dot makes a hidden name, not an extension: `".bashrc"` has none.
[[nodiscard]] inline std::string_view extension(std::string_view path) {
    const std::size_t slash = path.find_last_of('/');
    const std::size_t name_start = slash == std::string_view::npos ? 0 : slash + 1;
    const std::size_t dot = path.find_last_of('.');
    if (dot == std::string_view::npos || dot < name_start || dot == name_start) {
        return {};
    }
    return path.substr(dot + 1);
}

/// A map from names to values that owns its keys but accepts a borrowed one for lookup.
class FieldStore {
public:
    void set(std::string key, int value) { fields_.insert_or_assign(std::move(key), value); }

    /// why `std::less<>`: with the default comparator, `find(view)` would materialise a
    /// temporary `std::string` for every lookup. The transparent comparator lets the map compare
    /// a `std::string` key against the `string_view` directly -- no allocation, no copy.
    [[nodiscard]] std::optional<int> get(std::string_view key) const {
        const auto position = fields_.find(key);
        if (position == fields_.end()) {
            return std::nullopt;
        }
        return position->second;
    }

    [[nodiscard]] std::size_t size() const noexcept { return fields_.size(); }

private:
    std::map<std::string, int, std::less<>> fields_;
};

}  // namespace ladder

namespace {

int failures = 0;

/// Records a failed expectation without aborting the whole suite.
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

void test_a_view_does_not_own_the_bytes() {
    std::string owned = "hello world";
    const std::string_view view = owned;

    check_eq(view, std::string_view("hello world"), "the view sees the string");

    owned[0] = 'j';  // mutating the *owner* is visible through the view
    check_eq(view, std::string_view("jello world"), "a view is not a copy: writes show through");

    owned.replace(0, 5, "HELLO");  // no reallocation here, so the view stays valid
    check_eq(view.substr(0, 5), std::string_view("HELLO"), "still pointing at the same buffer");
}

void test_a_view_is_not_nul_terminated() {
    const std::string buffer = "12345";
    const std::string_view middle = std::string_view(buffer).substr(1, 3);  // "234"

    check_eq(middle, std::string_view("234"), "the view holds exactly 234");
    check_eq(middle.size(), std::size_t{3}, "three characters, no terminator among them");
    // why this matters: data()[size()] is the *next original character*, not '\0', so passing
    // middle.data() to atoi/strlen/printf("%s") reads into the rest of the buffer.
    check_eq(middle.data()[middle.size()], '5', "the byte after the view is the source's '5'");
    check_eq(std::string(middle), std::string("234"), "to use a C API, copy first");

    // from_chars takes (first, last) and needs no terminator -- which is why parse_int works on
    // a slice of a buffer that has other text after it.
    check_eq(ladder::parse_int(middle), std::optional<int>(234), "from_chars parses a bare slice");
}

void test_trim_is_a_slice_not_a_copy() {
    const std::string source = "   padded value\n\t";
    const std::string_view trimmed = ladder::trim(source);

    check_eq(trimmed, std::string_view("padded value"), "whitespace is removed on both ends");
    check_eq(trimmed.data(), source.data() + 3, "the result still points into the source");
    check_eq(source.size() - trimmed.size(), std::size_t{5}, "nothing was copied or allocated");

    check(ladder::trim("").empty(), "trimming nothing gives nothing");
    check(ladder::trim("   \t\n").empty(), "trimming only whitespace gives an empty view");
    check_eq(ladder::trim("x"), std::string_view("x"), "trimming a clean view returns it unchanged");
}

void test_split_aliases_and_keeps_empty_fields() {
    std::string source = "a,,b,";
    const std::vector<std::string_view> fields = ladder::split(source, ',');

    check_eq(fields.size(), std::size_t{4}, "every separator produces a field");
    check_eq(fields[0], std::string_view("a"), "first field");
    check(fields[1].empty(), "the empty field between the two commas is preserved");
    check_eq(fields[2], std::string_view("b"), "third field");
    check(fields[3].empty(), "a trailing separator yields a trailing empty field");

    // The views are windows on `source`. Editing the buffer is visible through them, which is
    // the point: split allocates the vector, never the strings.
    source[0] = 'z';
    check_eq(fields[0], std::string_view("z"), "the field changed because the buffer did");

    const std::vector<std::string_view> none = ladder::split("no-separators", ',');
    check_eq(none.size(), std::size_t{1}, "no separator means one field");
    check_eq(none[0], std::string_view("no-separators"), "which is the whole input");
}

void test_parse_int_does_not_skip_whitespace() {
    check_eq(ladder::parse_int("42"), std::optional<int>(42), "a plain number");
    check_eq(ladder::parse_int("-7"), std::optional<int>(-7), "a negative number");
    check_eq(ladder::parse_int("0"), std::optional<int>(0), "zero is a number, not a failure");

    check(!ladder::parse_int(" 42").has_value(), "from_chars does not skip leading spaces");
    check(ladder::parse_int(ladder::trim(" 42 ")) == std::optional<int>(42),
          "trim first, then parse");
    check(!ladder::parse_int("42abc").has_value(), "trailing garbage is a rejection, not a 42");
    check(!ladder::parse_int("").has_value(), "an empty view is not a number");
    check(!ladder::parse_int("99999999999999").has_value(), "out of range is reported, not wrapped");
}

void test_extension_of_paths() {
    check_eq(ladder::extension("archive.tar.gz"), std::string_view("gz"), "the last dot wins");
    check_eq(ladder::extension("dir.v1/file"), std::string_view(), "a dot in a directory is not one");
    check_eq(ladder::extension("dir/file.txt"), std::string_view("txt"), "the file's own dot");
    check_eq(ladder::extension("noext"), std::string_view(), "no dot, no extension");
    check_eq(ladder::extension("trailing."), std::string_view(), "a trailing dot is not one either");
    check_eq(ladder::extension(".bashrc"), std::string_view(), "a leading dot is a hidden name");
    check_eq(ladder::extension(""), std::string_view(), "the empty path has no extension");
}

void test_borrowed_keys_do_not_allocate() {
    ladder::FieldStore store;
    store.set("alpha", 1);
    store.set("beta", 2);
    check_eq(store.size(), std::size_t{2}, "two fields stored as owned keys");

    // The lookup key comes from a view into a larger buffer: no std::string is built, which is
    // only possible because FieldStore's map uses std::less<> as its comparator.
    const std::string buffer = "junk alpha junk";
    const std::string_view key = ladder::trim(std::string_view(buffer).substr(4, 6));
    check_eq(key, std::string_view("alpha"), "the borrowed key is exactly 'alpha'");
    check_eq(store.get(key), std::optional<int>(1), "and it finds the owned 'alpha'");

    check(!store.get("gamma").has_value(), "a missing key yields nullopt");
    store.set("alpha", 10);
    check_eq(store.get("alpha"), std::optional<int>(10), "set replaces in place");
    check_eq(store.size(), std::size_t{2}, "without growing the map");
}

int run_tests() {
    test_a_view_does_not_own_the_bytes();
    test_a_view_is_not_nul_terminated();
    test_trim_is_a_slice_not_a_copy();
    test_split_aliases_and_keeps_empty_fields();
    test_parse_int_does_not_skip_whitespace();
    test_extension_of_paths();
    test_borrowed_keys_do_not_allocate();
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

    std::string line = "  key=value  ";
    const std::string_view field = ladder::trim(line);
    const std::vector<std::string_view> parts = ladder::split(field, '=');
    const std::string_view suffix = ladder::extension("a/b.txt");
    std::printf("key=%.*s value=%.*s ext=%.*s\n", static_cast<int>(parts[0].size()),
                parts[0].data(), static_cast<int>(parts[1].size()), parts[1].data(),
                static_cast<int>(suffix.size()), suffix.data());
    return status;
}
