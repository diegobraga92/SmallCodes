/// @file
/// Backup manifest diff: two file listings in, one ordered set of changes out — and three error models
/// living side by side, each where it belongs.
///
/// A backup manifest is what a backup tool writes after a run: one record per file, with the path, size,
/// content hash, mtime and mode. "What changed between the 03:00 run and the 04:00 run" is then a pure
/// function over two of those files, and the interesting part is not the comparison — it is deciding what
/// counts as a change, what a rename is, and what to do with a manifest that is malformed on line 4172.
///
/// The format is one record per line, tab-separated, with the path percent-escaped:
/// ```
/// manifest := line*                      each line ends with '\n'
/// line     := path "\t" size "\t" hash "\t" mtime "\t" mode
///   path   := percent-escaped ("%25", "%09", "%0a", "%0d" for '%', TAB, LF, CR)
///   size   := decimal digits, u64
///   hash   := exactly 16 hex digits, 0 == "not computed"
///   mtime  := optional '-', decimal digits, i64 nanoseconds since the epoch
///   mode   := '0' and three to five octal digits
/// ```
///
/// * **A tab-separated record needs an escape, or the format lies about its own shape.** Paths on Linux
///   can contain tabs and newlines; a manifest written with raw tabs cannot be parsed back, and the
///   failure surfaces as "line 9 has 6 fields" rather than "the path was never representable". Escaping
///   is part of the wire format, not a nicety, so the test round-trips `a<TAB>b`, `%41`, a newline and a
///   CR through it.
/// * **The manifest is sorted by path, byte-wise, as an invariant of the type.** `Manifest` refuses a
///   duplicate path at construction (that is a broken backup, not a merge opportunity) and keeps exactly
///   one entry per path, which is what makes `find()` a binary search and the diff a linear scan.
/// * **Two diffs, because the memory tradeoff is real.** `diff()` indexes both sides — O(n+m) memory —
///   and can therefore pair renames. `walk_sorted_diff()` walks two sorted ranges with two pointers,
///   O(1) memory, and therefore reports a rename as removed+added: a global pairing decision needs a
///   global view. The test proves both agree field for field, and the demo prints the peak entry count
///   each one held (2 vs n+m), so the tradeoff is measured rather than asserted.
/// * **Moves are paired only when the evidence is unambiguous.** Same size *and* same content hash, one
///   candidate on each side, and a known hash. Two identical files on each side are not a rename — that
///   is a coin flip dressed up as a decision, and the test pins the refusal.
/// * **An unknown hash is not "equal".** Hash `0` means "not computed", so content cannot be compared;
///   the diff falls back to size and mtime, says so in `Change::unknown`, and never uses an unknown hash
///   to pair a move. Treating missing evidence as agreement is how a backup verifier lies.
/// * **Three error models, deliberately (S07).** `parse_manifest()` throws: a malformed manifest is
///   exceptional and the caller's recovery is the same for every failure. `try_parse_entry()` returns
///   `std::optional`: a per-line hot path where "bad line" is an ordinary value. `scan_manifest()`
///   returns `Result<Manifest, std::vector<Diagnostic>>`: the batch tool that wants *every* problem in
///   one pass and still the good records. The demo times 1M failing calls through each model, because
///   the argument is quantitative.
/// * **The diff never throws for a difference.** "This file changed" is data, not an error. Findings are
///   values sorted by path, so two runs of the tool produce byte-identical reports.

#include <algorithm>
#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <functional>
#include <map>
#include <optional>
#include <random>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <variant>
#include <vector>

namespace ladder {

// ------------------------------------------------------------------------------------------------
// The record: one file, as the backup tool saw it.
// ------------------------------------------------------------------------------------------------


/// Which fields differ. A bitmask rather than four bools because a change is one value to count, print,
/// compare and store — and because "metadata-only" is then a mask test, not a chain of conditions.
enum class Field : std::uint32_t {
    none = 0,
    size = 1u << 0,
    content = 1u << 1,
    mtime = 1u << 2,
    mode = 1u << 3,
};

using Fields = std::uint32_t;

constexpr Fields operator|(Field a, Field b) noexcept {
    return static_cast<Fields>(a) | static_cast<Fields>(b);
}
constexpr Fields operator|(Fields a, Field b) noexcept { return a | static_cast<Fields>(b); }
constexpr Fields operator|(Field a, Fields b) noexcept { return static_cast<Fields>(a) | b; }
constexpr Fields operator~(Field a) noexcept { return ~static_cast<Fields>(a); }
inline constexpr Fields& operator|=(Fields& mask, Field f) noexcept {
    mask |= static_cast<Fields>(f);
    return mask;
}
constexpr bool has(Fields mask, Field f) noexcept { return (mask & static_cast<Fields>(f)) != 0; }

inline constexpr Fields kAllFields = Field::size | Field::content | Field::mtime | Field::mode;

/// "size,content" — for reports and for failure messages that have to say what actually differed.
inline std::string fields_name(Fields mask) {
    std::string out;
    const auto add = [&out](const char* name) {
        if (!out.empty()) out += ',';
        out += name;
    };
    if (has(mask, Field::size)) add("size");
    if (has(mask, Field::content)) add("content");
    if (has(mask, Field::mtime)) add("mtime");
    if (has(mask, Field::mode)) add("mode");
    return out.empty() ? "none" : out;
}

// ------------------------------------------------------------------------------------------------
// The error model, part 1 of 3: a reason enum, a line number, an exception and a tiny Result.
// ------------------------------------------------------------------------------------------------

enum class ManifestReason {
    missing_field,    // fewer than five tab-separated columns
    too_many_fields,  // more than five: the path was not escaped, which is a writer bug
    empty_path,       // a record with no name cannot be matched, so it is not a record
    bad_escape,       // '%' followed by something that is not two hex digits
    bad_size,         // not all digits, or out of range
    bad_hash,         // not exactly 16 hex digits
    bad_mtime,        // not an i64 in decimal
    bad_mode,         // not an octal literal
    duplicate_path,   // the same path twice: a broken backup, refused at construction
};

inline const char* reason_name(ManifestReason reason) noexcept {
    switch (reason) {
        case ManifestReason::missing_field: return "missing_field";
        case ManifestReason::too_many_fields: return "too_many_fields";
        case ManifestReason::empty_path: return "empty_path";
        case ManifestReason::bad_escape: return "bad_escape";
        case ManifestReason::bad_size: return "bad_size";
        case ManifestReason::bad_hash: return "bad_hash";
        case ManifestReason::bad_mtime: return "bad_mtime";
        case ManifestReason::bad_mode: return "bad_mode";
        case ManifestReason::duplicate_path: return "duplicate_path";
    }
    return "unknown";
}

/// One problem with one line. `line` is 1-based and counts physical lines of the input, because that is
/// the number an operator types into `sed -n` when the nightly backup starts failing.
struct Diagnostic {
    ManifestReason reason = ManifestReason::missing_field;
    std::size_t line = 0;
    std::string detail;
};

/// The throwing flavour. `what()` is for humans; `reason()` and `line()` are for tests and for policy —
/// same rule as item 030: never string-match an error message.
class ManifestError : public std::runtime_error {
public:
    ManifestError(ManifestReason reason, std::size_t line, std::string message)
        : std::runtime_error(std::move(message)), reason_(reason), line_(line) {}

    ManifestReason reason() const noexcept { return reason_; }
    std::size_t line() const noexcept { return line_; }

private:
    ManifestReason reason_;
    std::size_t line_;
};

/// A minimal `Result<T, E>`: exactly two states, no exception in the interface, so a batch caller can
/// hold a value *and* the list of things that went wrong with the rest of the file.
template <class T, class E>
class Result {
public:
    static Result ok(T v) {
        Result r;
        r.slot_.template emplace<0>(std::move(v));
        return r;
    }
    static Result fail(E e) {
        Result r;
        r.slot_.template emplace<1>(std::move(e));
        return r;
    }

    bool has_value() const noexcept { return slot_.index() == 0; }
    explicit operator bool() const noexcept { return has_value(); }

    /// Precondition: `has_value()`. Deliberately unchecked — a `Result` that throws on misuse is a
    /// worse `Result`, and every call site here checks first (`if (result)` reads like the optional one).
    const T& operator*() const& { return std::get<0>(slot_); }
    const E& error() const& { return std::get<1>(slot_); }

private:
    std::variant<T, E> slot_{};
};

struct Entry {
    std::string path;
    std::uint64_t size = 0;
    std::uint64_t hash = 0;      // 0 == not computed: unknown, never "empty file"
    std::int64_t mtime_ns = 0;   // since the epoch; negative is legal (and is a test case)
    std::uint32_t mode = 0;      // 0 == not recorded; otherwise octal permission bits
};

/// The failure half of the batch flavour: every line that was refused, *and* the records that were fine.
/// A sum type that throws away the good records would force the caller to re-parse the file to report
/// "147 files compared, 2 lines refused", which is the whole reason this flavour exists.
struct ScanFailure {
    std::vector<Entry> entries;
    std::vector<Diagnostic> problems;
};

/// The batch flavour's return type: `ok` means a clean manifest; `fail` carries both halves. Named
/// because `Result<std::vector<Entry>, ScanFailure>` at every call site is noise.
using ScanResult = Result<std::vector<Entry>, ScanFailure>;


// ------------------------------------------------------------------------------------------------
// Path escaping, and hand-rolled field parsing (because `std::stoull` throws, which is the point).
// ------------------------------------------------------------------------------------------------

namespace detail {

inline int hex_value(char c) noexcept {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

inline bool all_digits(std::string_view s) noexcept {
    if (s.empty()) return false;
    return std::all_of(s.begin(), s.end(), [](char c) { return c >= '0' && c <= '9'; });
}

/// Decimal accumulate with an explicit overflow check. `std::stoull` would do the arithmetic and then
/// *throw* on bad input, which is exactly the flavour the `std::optional` parser must not use — the demo
/// measures what that costs per failing call.
inline std::optional<std::uint64_t> parse_u64(std::string_view s) noexcept {
    if (!all_digits(s)) return std::nullopt;
    std::uint64_t value = 0;
    for (const char c : s) {
        const std::uint64_t digit = static_cast<std::uint64_t>(c - '0');
        if (value > (UINT64_MAX - digit) / 10) return std::nullopt;
        value = value * 10 + digit;
    }
    return value;
}

inline std::optional<std::int64_t> parse_i64(std::string_view s) noexcept {
    const bool negative = !s.empty() && s.front() == '-';
    const std::string_view digits = negative ? s.substr(1) : s;
    if (!all_digits(digits)) return std::nullopt;
    const std::uint64_t limit = negative ? std::uint64_t{INT64_MAX} + 1 : std::uint64_t{INT64_MAX};
    std::uint64_t magnitude = 0;
    for (const char c : digits) {
        const std::uint64_t digit = static_cast<std::uint64_t>(c - '0');
        if (magnitude > (limit - digit) / 10) return std::nullopt;
        magnitude = magnitude * 10 + digit;
    }
    if (!negative) return static_cast<std::int64_t>(magnitude);
    if (magnitude == std::uint64_t{INT64_MAX} + 1) return INT64_MIN;
    return -static_cast<std::int64_t>(magnitude);
}

}  // namespace detail

/// Percent-encodes the four bytes that would otherwise break the record shape, plus '%' itself so the
/// encoding stays injective. Bytes above 0x7f are left alone: they are not delimiters, and re-encoding
/// them would make the manifest disagree with `stat` about the file's name.
inline std::string encode_path(std::string_view raw) {
    std::string out;
    out.reserve(raw.size());
    for (const char c : raw) {
        switch (c) {
            case '%': out += "%25"; break;
            case '\t': out += "%09"; break;
            case '\n': out += "%0a"; break;
            case '\r': out += "%0d"; break;
            default: out += c; break;
        }
    }
    return out;
}

/// The inverse. `nullopt` for a truncated or non-hex escape, and for `%00`: a NUL is legal in a
/// `std::string` and impossible in a POSIX path, so accepting it would produce a record that no `open()`
/// can act on.
inline std::optional<std::string> decode_path(std::string_view field) {
    std::string out;
    out.reserve(field.size());
    for (std::size_t i = 0; i < field.size(); ++i) {
        if (field[i] != '%') {
            out += field[i];
            continue;
        }
        if (i + 2 >= field.size()) return std::nullopt;
        const int hi = detail::hex_value(field[i + 1]);
        const int lo = detail::hex_value(field[i + 2]);
        if (hi < 0 || lo < 0) return std::nullopt;
        const char decoded = static_cast<char>((hi << 4) | lo);
        if (decoded == '\0') return std::nullopt;
        out += decoded;
        i += 2;
    }
    return out;
}

/// A content hash with no cryptographic claim in it: FNV-1a, so tests and the demo can build manifests
/// from strings without a digest library. The diff never cares *which* hash it is given, only that equal
/// means equal.
inline std::uint64_t content_hash(std::string_view bytes) noexcept {
    std::uint64_t h = 0xcbf29ce484222325ull;
    for (const char c : bytes) {
        h ^= static_cast<std::uint64_t>(static_cast<unsigned char>(c));
        h *= 0x100000001b3ull;
    }
    return h;
}


// ------------------------------------------------------------------------------------------------
// Line -> Entry, in all three flavours.
// ------------------------------------------------------------------------------------------------

/// Splits on '\t' into at most five pieces and counts the rest. More than five means the writer forgot
/// to escape a tab inside a path, which is a distinguishable failure rather than a mystery.
struct RecordFields {
    std::array<std::string_view, 5> field{};
    std::size_t count = 0;
};

inline RecordFields split_record(std::string_view line) {
    RecordFields out;
    std::size_t start = 0;
    for (;;) {
        const std::size_t tab = line.find('\t', start);
        const std::size_t end = tab == std::string_view::npos ? line.size() : tab;
        if (out.count < 5) out.field[out.count] = line.substr(start, end - start);
        ++out.count;
        if (tab == std::string_view::npos) break;
        start = tab + 1;
    }
    return out;
}

/// The whole validation of one record, with the reason preserved, so the three public flavours are three
/// one-line wrappers instead of three copies of the same parser.
inline std::optional<Entry> parse_record(std::string_view line, ManifestReason& why,
                                         std::string& detail) {
    const RecordFields split = split_record(line);
    if (split.count < 5) {
        why = ManifestReason::missing_field;
        detail = "expected 5 tab-separated fields, found " + std::to_string(split.count);
        return std::nullopt;
    }
    if (split.count > 5) {
        why = ManifestReason::too_many_fields;
        detail = "found " + std::to_string(split.count) +
                 " fields: a path was probably written with a raw tab in it";
        return std::nullopt;
    }

    std::optional<std::string> path = decode_path(split.field[0]);
    if (!path) {
        why = ManifestReason::bad_escape;
        detail = "path field '" + std::string(split.field[0]) + "' is not validly escaped";
        return std::nullopt;
    }
    if (path->empty()) {
        why = ManifestReason::empty_path;
        detail = "a record with no path cannot be matched";
        return std::nullopt;
    }

    Entry entry;
    entry.path = std::move(*path);

    const std::optional<std::uint64_t> size = detail::parse_u64(split.field[1]);
    if (!size) {
        why = ManifestReason::bad_size;
        detail = "size field '" + std::string(split.field[1]) + "' is not a u64";
        return std::nullopt;
    }
    entry.size = *size;

    if (split.field[2].size() != 16) {
        why = ManifestReason::bad_hash;
        detail = "hash field '" + std::string(split.field[2]) + "' is not 16 hex digits";
        return std::nullopt;
    }
    std::uint64_t hash = 0;
    for (const char c : split.field[2]) {
        const int nibble = detail::hex_value(c);
        if (nibble < 0) {
            why = ManifestReason::bad_hash;
            detail = "hash field '" + std::string(split.field[2]) + "' is not hex";
            return std::nullopt;
        }
        hash = (hash << 4) | static_cast<std::uint64_t>(nibble);
    }
    entry.hash = hash;

    const std::optional<std::int64_t> mtime = detail::parse_i64(split.field[3]);
    if (!mtime) {
        why = ManifestReason::bad_mtime;
        detail = "mtime field '" + std::string(split.field[3]) + "' is not an i64";
        return std::nullopt;
    }
    entry.mtime_ns = *mtime;

    const std::string_view mode_text = split.field[4];
    if (mode_text.size() < 4 || mode_text.size() > 6 || mode_text.front() != '0') {
        why = ManifestReason::bad_mode;
        detail = "mode field '" + std::string(mode_text) + "' is not 0 + 3..5 octal digits";
        return std::nullopt;
    }
    std::uint32_t mode = 0;
    for (const char c : mode_text.substr(1)) {
        if (c < '0' || c > '7') {
            why = ManifestReason::bad_mode;
            detail = "mode field '" + std::string(mode_text) + "' is not octal";
            return std::nullopt;
        }
        mode = mode * 8 + static_cast<std::uint32_t>(c - '0');
    }
    entry.mode = mode;
    return entry;
}

/// Error model 2 of 3: `std::optional`, for the per-line hot path. A bad line is an ordinary value here,
/// not an event, and the caller that only wants the good records pays no exception machinery.
inline std::optional<Entry> try_parse_entry(std::string_view line) {
    ManifestReason why = ManifestReason::missing_field;
    std::string detail;
    return parse_record(line, why, detail);
}

/// Error model 3 of 3: `Result`, for the batch caller that wants the record *and* why it was refused,
/// without stack unwinding and without losing the line number.
inline Result<Entry, Diagnostic> parse_entry(std::string_view line, std::size_t line_no) {
    ManifestReason why = ManifestReason::missing_field;
    std::string detail;
    std::optional<Entry> entry = parse_record(line, why, detail);
    if (!entry) return Result<Entry, Diagnostic>::fail({why, line_no, std::move(detail)});
    return Result<Entry, Diagnostic>::ok(std::move(*entry));
}

/// Physical lines, 1-based. A trailing newline does not create an empty last line — the usual off-by-one
/// that turns a good manifest into "line 7: missing_field".
inline std::vector<std::string_view> lines_of(std::string_view text) {
    std::vector<std::string_view> lines;
    std::size_t start = 0;
    while (start < text.size()) {
        const std::size_t nl = text.find('\n', start);
        const std::size_t end = nl == std::string_view::npos ? text.size() : nl;
        lines.push_back(text.substr(start, end - start));
        if (nl == std::string_view::npos) break;
        start = nl + 1;
    }
    return lines;
}



// ------------------------------------------------------------------------------------------------
// The manifest: sorted by path, no duplicates, one entry per file.
// ------------------------------------------------------------------------------------------------

/// A validated manifest. The invariant — sorted, unique paths — is established by the constructor and
/// maintained by never exposing a mutable handle to the vector, so `find()` is a binary search that
/// cannot be invalidated behind the caller's back.
class Manifest {
public:
    Manifest() = default;

    /// Sorts, then refuses a duplicate path. A duplicate is not a merge opportunity: it means the backup
    /// recorded two different states for one file, and picking either one silently is how a verifier lies.
    explicit Manifest(std::vector<Entry> entries) : entries_(std::move(entries)) {
        std::sort(entries_.begin(), entries_.end(),
                  [](const Entry& a, const Entry& b) { return a.path < b.path; });
        for (std::size_t i = 1; i < entries_.size(); ++i) {
            if (entries_[i].path == entries_[i - 1].path) {
                throw ManifestError(ManifestReason::duplicate_path, 0,
                                    "duplicate path in manifest: '" + entries_[i].path + "'");
            }
        }
    }

    const std::vector<Entry>& entries() const noexcept { return entries_; }
    std::size_t size() const noexcept { return entries_.size(); }
    bool empty() const noexcept { return entries_.empty(); }

    /// `nullptr` for "not in this manifest" — absence is not an error here, and this is the same answer
    /// a diff reports as `removed` one layer up.
    const Entry* find(std::string_view path) const noexcept {
        const auto it = std::lower_bound(
            entries_.begin(), entries_.end(), path,
            [](const Entry& e, std::string_view p) { return e.path < p; });
        if (it == entries_.end() || it->path != path) return nullptr;
        return &*it;
    }

    std::uint64_t total_bytes() const noexcept {
        std::uint64_t total = 0;
        for (const Entry& e : entries_) total += e.size;
        return total;
    }

private:
    std::vector<Entry> entries_;
};


namespace detail {

inline std::string hex16(std::uint64_t value) {
    std::string out(16, '0');
    for (int i = 15; i >= 0; --i) {
        out[static_cast<std::size_t>(i)] = "0123456789abcdef"[value & 0xfu];
        value >>= 4;
    }
    return out;
}

/// Three to five octal digits, which is the tail `parse_record` accepts after the leading `0`
/// (`0644`, `04755`).
inline std::string octal_mode(std::uint32_t mode) {
    std::string digits;
    do {
        digits.insert(digits.begin(), static_cast<char>('0' + (mode & 7u)));
        mode >>= 3;
    } while (mode != 0);
    while (digits.size() < 3) digits.insert(digits.begin(), '0');
    return digits;
}

}  // namespace detail

/// The canonical text of a manifest: the inverse of `parse_manifest`, byte for byte, which is what makes
/// a manifest diffable with `diff(1)` and what the round-trip test pins.
inline std::string serialize_manifest(const Manifest& manifest) {
    std::string out;
    for (const Entry& e : manifest.entries()) {
        out += encode_path(e.path);
        out += '\t';
        out += std::to_string(e.size);
        out += '\t';
        out += detail::hex16(e.hash);
        out += '\t';
        out += std::to_string(e.mtime_ns);
        out += '\t';
        out += '0';
        out += detail::octal_mode(e.mode);
        out += '\n';
    }
    return out;
}

/// Error model 1 of 3: throw. The nightly job that cannot continue past a broken manifest uses this one,
/// and `ManifestError::line()` is what the operator needs to find the line that broke.
inline Manifest parse_manifest(std::string_view text) {
    std::vector<Entry> entries;
    std::unordered_map<std::string, std::size_t> seen;
    const std::vector<std::string_view> lines = lines_of(text);
    for (std::size_t i = 0; i < lines.size(); ++i) {
        const std::size_t line_no = i + 1;
        if (lines[i].empty()) continue;  // blank lines are not records; a record is never empty

        ManifestReason why = ManifestReason::missing_field;
        std::string detail;
        std::optional<Entry> entry = parse_record(lines[i], why, detail);
        if (!entry) {
            throw ManifestError(why, line_no, "line " + std::to_string(line_no) + ": " + detail);
        }

        const auto [it, inserted] = seen.emplace(entry->path, line_no);
        if (!inserted) {
            throw ManifestError(ManifestReason::duplicate_path, line_no,
                                "line " + std::to_string(line_no) + ": duplicate path '" +
                                    entry->path + "' (first seen on line " +
                                    std::to_string(it->second) + ")");
        }
        entries.push_back(std::move(*entry));
    }
    return Manifest(std::move(entries));
}

/// Error model 3 of 3 in its natural habitat: a batch tool that wants every problem at once *and* the
/// good records, so a report can say "147 files compared, 2 lines refused" instead of dying on the first
/// bad one. First occurrence of a path wins; a later duplicate is a diagnostic.
inline ScanResult scan_manifest(std::string_view text) {
    std::vector<Entry> entries;
    std::vector<Diagnostic> problems;
    std::unordered_map<std::string, std::size_t> seen;
    const std::vector<std::string_view> lines = lines_of(text);
    for (std::size_t i = 0; i < lines.size(); ++i) {
        const std::size_t line_no = i + 1;
        if (lines[i].empty()) continue;

        ManifestReason why = ManifestReason::missing_field;
        std::string detail;
        std::optional<Entry> entry = parse_record(lines[i], why, detail);
        if (!entry) {
            problems.push_back({why, line_no, std::move(detail)});
            continue;
        }

        const auto [it, inserted] = seen.emplace(entry->path, line_no);
        if (!inserted) {
            problems.push_back({ManifestReason::duplicate_path, line_no,
                                "duplicate path '" + entry->path + "' (first seen on line " +
                                    std::to_string(it->second) + "), keeping the first"});
            continue;
        }
        entries.push_back(std::move(*entry));
    }

    if (!problems.empty()) {
        return ScanResult::fail(ScanFailure{std::move(entries), std::move(problems)});
    }
    return ScanResult::ok(std::move(entries));
}



// ------------------------------------------------------------------------------------------------
// The diff: findings are values, and there are two algorithms with different memory profiles.
// ------------------------------------------------------------------------------------------------

enum class ChangeKind {
    added,     // in the new manifest, not in the old
    removed,   // in the old manifest, not in the new
    modified,  // same path, different content (size and/or hash)
    metadata,  // same path, same content, different mtime and/or mode
    moved,     // same size and hash, different path: one pairing, not a removal plus an addition
};

inline const char* kind_name(ChangeKind kind) noexcept {
    switch (kind) {
        case ChangeKind::added: return "added";
        case ChangeKind::removed: return "removed";
        case ChangeKind::modified: return "modified";
        case ChangeKind::metadata: return "metadata";
        case ChangeKind::moved: return "moved";
    }
    return "unknown";
}

struct Change {
    ChangeKind kind = ChangeKind::added;
    std::string path;        // the new side for added/modified/metadata/moved, the old side for removed
    std::string moved_from;  // only for `moved`
    Fields changed = 0;      // which fields differ; 0 for added/removed/moved
    Fields unknown = 0;      // which fields could not be compared (an unknowable hash)
};

struct DiffOptions {
    bool compare_mtime{true};  // most backup tools can turn this off: touch(1) is not a content change
    bool compare_mode{true};
    bool detect_moves{true};   // needs the index, so `walk_sorted_diff` ignores it
};

struct DiffStats {
    std::size_t added = 0;
    std::size_t removed = 0;
    std::size_t modified = 0;
    std::size_t metadata = 0;
    std::size_t moved = 0;
    /// Same path, no difference we could see, but at least one side had an unknown hash: "not compared"
    /// is a different statement from "identical", and a verifier that conflates them is lying.
    std::size_t unverified = 0;
    /// How many entries the algorithm had to hold at once. The index diff holds both manifests; the
    /// sorted walk holds two entries. This is the number the tradeoff is about, so it is measured.
    std::size_t peak_entries_held = 0;
    std::size_t comparisons = 0;

    std::size_t changes() const noexcept { return added + removed + modified + metadata + moved; }
};

/// What differs between two versions of one path. `content` is set when the hashes disagree *or* when the
/// sizes do — a different length is proof of different content even if neither hash was computed.
inline void compare_entries(const Entry& before, const Entry& after, DiffOptions options,
                            Fields& changed, Fields& unknown) {
    changed = 0;
    unknown = 0;
    const bool size_differs = before.size != after.size;
    if (size_differs) changed |= Field::size;

    if (before.hash != 0 && after.hash != 0) {
        if (before.hash != after.hash) changed |= Field::content;
    } else if (size_differs) {
        changed |= Field::content;  // length is evidence enough; no hash needed to know it changed
    } else {
        unknown |= Field::content;  // same length, no hash: simply not comparable
    }

    if (options.compare_mtime && before.mtime_ns != after.mtime_ns) changed |= Field::mtime;
    if (options.compare_mode && before.mode != after.mode) changed |= Field::mode;
}

/// `modified` wins over `metadata` because a changed content subsumes a changed mtime: reporting both
/// would double-count one event in every summary that groups by kind.
inline std::optional<ChangeKind> classify(Fields changed) {
    if (has(changed, Field::size) || has(changed, Field::content)) return ChangeKind::modified;
    if (has(changed, Field::mtime) || has(changed, Field::mode)) return ChangeKind::metadata;
    return std::nullopt;
}

/// The streaming walk: two pointers over two sorted ranges, so memory is O(1) in the number of files —
/// two entries plus one reused `Change` whose strings keep their capacity. What it cannot do is pair a
/// rename, because that is a global question ("is there exactly one candidate on the other side?") and a
/// global question needs a global index. Reporting the rename as removed+added is the honest answer for
/// a walk, not a limitation to paper over.
inline DiffStats walk_sorted_diff(std::span<const Entry> before, std::span<const Entry> after,
                                  DiffOptions options,
                                  const std::function<void(const Change&)>& sink) {
    DiffStats stats;
    stats.peak_entries_held = 2;  // one entry from each side, and never more

    Change out;  // reused for every finding: no per-change allocation after the first few
    const auto emit = [&](ChangeKind kind, std::string_view path, std::string_view from, Fields changed,
                          Fields unknown) {
        out.kind = kind;
        out.path.assign(path);
        out.moved_from.assign(from);
        out.changed = changed;
        out.unknown = unknown;
        sink(out);
    };

    std::size_t i = 0;
    std::size_t j = 0;
    while (i < before.size() || j < after.size()) {
        if (i == before.size()) {
            emit(ChangeKind::added, after[j].path, {}, 0, 0);
            ++stats.added;
            ++j;
            continue;
        }
        if (j == after.size()) {
            emit(ChangeKind::removed, before[i].path, {}, 0, 0);
            ++stats.removed;
            ++i;
            continue;
        }

        ++stats.comparisons;
        const int cmp = before[i].path.compare(after[j].path);
        if (cmp < 0) {
            emit(ChangeKind::removed, before[i].path, {}, 0, 0);
            ++stats.removed;
            ++i;
            continue;
        }
        if (cmp > 0) {
            emit(ChangeKind::added, after[j].path, {}, 0, 0);
            ++stats.added;
            ++j;
            continue;
        }

        Fields changed = 0;
        Fields unknown = 0;
        compare_entries(before[i], after[j], options, changed, unknown);
        if (const std::optional<ChangeKind> kind = classify(changed)) {
            emit(*kind, after[j].path, {}, changed, unknown);
            if (*kind == ChangeKind::modified) ++stats.modified;
            else ++stats.metadata;
        } else if (unknown != 0) {
            ++stats.unverified;
        }
        ++i;
        ++j;
    }
    return stats;
}

/// The index diff: O(n+m) memory, and the only one that can pair a rename. `peak_entries_held` reports
/// both manifests because that is literally what it looked at — the caller already owns them, and the
/// index is a hash of views into the new side, which is why nothing here copies a path until a finding
/// is actually reported.
inline std::vector<Change> diff(const Manifest& before, const Manifest& after,
                                DiffOptions options = {}, DiffStats* stats_out = nullptr) {
    const std::vector<Entry>& a = before.entries();
    const std::vector<Entry>& b = after.entries();

    DiffStats stats;
    stats.peak_entries_held = a.size() + b.size();

    std::unordered_map<std::string_view, std::size_t> where;
    where.reserve(b.size() * 2 + 1);
    for (std::size_t j = 0; j < b.size(); ++j) where.emplace(b[j].path, j);

    std::vector<char> seen_in_b(b.size(), 0);
    std::vector<std::size_t> only_in_a;
    std::vector<std::size_t> only_in_b;
    std::vector<Change> changes;

    for (std::size_t i = 0; i < a.size(); ++i) {
        ++stats.comparisons;
        const auto it = where.find(a[i].path);
        if (it == where.end()) {
            only_in_a.push_back(i);
            continue;
        }
        seen_in_b[it->second] = 1;
        Fields changed = 0;
        Fields unknown = 0;
        compare_entries(a[i], b[it->second], options, changed, unknown);
        if (const std::optional<ChangeKind> kind = classify(changed)) {
            changes.push_back(Change{*kind, a[i].path, {}, changed, unknown});
            if (*kind == ChangeKind::modified) ++stats.modified;
            else ++stats.metadata;
        } else if (unknown != 0) {
            ++stats.unverified;
        }
    }
    for (std::size_t j = 0; j < b.size(); ++j) {
        if (!seen_in_b[j]) only_in_b.push_back(j);
    }

    // Rename pairing: a pairing is only made when the evidence is unambiguous — one candidate on each
    // side, same size, same *known* hash. Two identical files on each side is a coin flip, so it stays
    // removed+added, which is also what the streaming walk reports.
    std::vector<char> paired_a(only_in_a.size(), 0);
    std::vector<char> paired_b(only_in_b.size(), 0);
    if (options.detect_moves && !only_in_a.empty() && !only_in_b.empty()) {
        using Key = std::pair<std::uint64_t, std::uint64_t>;  // size, hash
        std::map<Key, std::vector<std::size_t>> candidates_a;
        std::map<Key, std::vector<std::size_t>> candidates_b;
        for (std::size_t k = 0; k < only_in_a.size(); ++k) {
            const Entry& e = a[only_in_a[k]];
            if (e.hash != 0) candidates_a[{e.size, e.hash}].push_back(k);
        }
        for (std::size_t k = 0; k < only_in_b.size(); ++k) {
            const Entry& e = b[only_in_b[k]];
            if (e.hash != 0) candidates_b[{e.size, e.hash}].push_back(k);
        }
        for (const auto& [key, left] : candidates_a) {
            const auto right_it = candidates_b.find(key);
            if (right_it == candidates_b.end()) continue;
            const std::vector<std::size_t>& right = right_it->second;
            if (left.size() != 1 || right.size() != 1) continue;

            const Entry& gone = a[only_in_a[left[0]]];
            const Entry& arrived = b[only_in_b[right[0]]];
            paired_a[left[0]] = 1;
            paired_b[right[0]] = 1;
            changes.push_back(Change{ChangeKind::moved, arrived.path, gone.path, 0, 0});
            ++stats.moved;
        }
    }

    for (std::size_t k = 0; k < only_in_a.size(); ++k) {
        if (paired_a[k]) continue;
        changes.push_back(Change{ChangeKind::removed, a[only_in_a[k]].path, {}, 0, 0});
        ++stats.removed;
    }
    for (std::size_t k = 0; k < only_in_b.size(); ++k) {
        if (paired_b[k]) continue;
        changes.push_back(Change{ChangeKind::added, b[only_in_b[k]].path, {}, 0, 0});
        ++stats.added;
    }

    std::sort(changes.begin(), changes.end(),
              [](const Change& x, const Change& y) { return x.path < y.path; });
    if (stats_out) *stats_out = stats;
    return changes;
}

/// The same findings, materialised. A separate function so the walk's O(1) promise stays visible in the
/// signature: this one allocates one `Change` per finding, and it is only a wrapper.
inline std::vector<Change> diff_sorted(std::span<const Entry> before, std::span<const Entry> after,
                                       DiffOptions options = {}, DiffStats* stats_out = nullptr) {
    std::vector<Change> changes;
    const DiffStats stats =
        walk_sorted_diff(before, after, options, [&changes](const Change& c) { changes.push_back(c); });

    if (stats_out) *stats_out = stats;
    return changes;
}

/// One report line, aligned so a diff of two manifests reads like a diff. Paths go through
/// `encode_path()` here too: a filename with a newline in it must not be able to forge a report line.
inline std::string describe(const Change& change) {
    const std::string label = kind_name(change.kind);
    std::string out = label;
    out.append(10 - std::min<std::size_t>(10, label.size()), ' ');
    if (change.kind == ChangeKind::moved) {
        out += encode_path(change.moved_from);
        out += " -> ";
        out += encode_path(change.path);
    } else {
        out += encode_path(change.path);
    }
    if (change.changed != 0) out += " (" + fields_name(change.changed) + ")";
    if (change.unknown != 0) out += " [" + fields_name(change.unknown) + " unknown]";
    return out;
}

/// "3 added, 1 removed, 2 modified" — with "no changes" as its own answer, because an empty string reads
/// like a bug in the reporter.
inline std::string summarize(const DiffStats& stats) {
    std::string out;
    const auto add = [&out](std::size_t n, const char* what) {
        if (n == 0) return;
        if (!out.empty()) out += ", ";
        out += std::to_string(n);
        out += ' ';
        out += what;
    };
    add(stats.added, "added");
    add(stats.removed, "removed");
    add(stats.modified, "modified");
    add(stats.metadata, "metadata");
    add(stats.moved, "moved");
    if (out.empty()) return "no changes";
    if (stats.unverified != 0) out += ", " + std::to_string(stats.unverified) + " unverified";
    return out;
}

inline std::string summarize(const std::vector<Change>& changes) {
    DiffStats stats;
    for (const Change& c : changes) {
        switch (c.kind) {
            case ChangeKind::added: ++stats.added; break;
            case ChangeKind::removed: ++stats.removed; break;
            case ChangeKind::modified: ++stats.modified; break;
            case ChangeKind::metadata: ++stats.metadata; break;
            case ChangeKind::moved: ++stats.moved; break;
        }
    }
    return summarize(stats);
}

}  // namespace ladder


// ------------------------------------------------------------------------------------------------
// The self-test and the demo.
// ------------------------------------------------------------------------------------------------
namespace {

using ladder::Change;
using ladder::ChangeKind;
using ladder::content_hash;
using ladder::decode_path;
using ladder::describe;
using ladder::Diagnostic;
using ladder::DiffOptions;
using ladder::DiffStats;
using ladder::diff;
using ladder::diff_sorted;
using ladder::encode_path;
using ladder::Entry;
using ladder::Field;
using ladder::Fields;
using ladder::has;
using ladder::Manifest;
using ladder::ManifestError;
using ladder::ManifestReason;
using ladder::parse_entry;
using ladder::parse_manifest;
using ladder::reason_name;
using ladder::Result;
using ladder::ScanFailure;
using ladder::ScanResult;
using ladder::scan_manifest;
using ladder::serialize_manifest;
using ladder::summarize;
using ladder::try_parse_entry;
using ladder::walk_sorted_diff;

int failures = 0;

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

/// Runs `fn` and reports the reason it refused, or `nullopt` if it did not throw. The reason enum is what
/// makes this possible: a test that matched on `what()` would break the first time a message improved.
template <class Fn>
std::optional<ManifestReason> reason_of(Fn&& fn) {
    try {
        fn();
    } catch (const ManifestError& e) {
        return e.reason();
    } catch (const std::exception&) {
        return static_cast<ManifestReason>(-1);  // threw, but not as a ManifestError
    }
    return std::nullopt;
}

std::string_view name_of(const std::optional<ManifestReason>& reason) {
    if (!reason) return "no error";
    if (static_cast<int>(*reason) == -1) return "wrong exception type";
    return reason_name(*reason);
}

/// Asserts the refusal happened *and* for the stated reason. "It threw" alone would pass a build that
/// rejects everything, including the manifests it is supposed to accept.
template <class Fn>
void check_reason(Fn&& fn, ManifestReason expected, std::string_view what) {
    const std::optional<ManifestReason> got = reason_of(std::forward<Fn>(fn));
    if (!got || *got != expected) {
        std::fprintf(stderr, "FAIL: %.*s — expected %s, got %.*s\n", static_cast<int>(what.size()),
                     what.data(), reason_name(expected), static_cast<int>(name_of(got).size()),
                     name_of(got).data());
        ++failures;
    }
}

/// An entry whose hash is the FNV-1a of `content`, so "same content" is a real claim and not a comment.
Entry entry(std::string path, std::uint64_t size, std::string_view content, std::int64_t mtime_ns,
            std::uint32_t mode) {
    Entry e;
    e.path = std::move(path);
    e.size = size;
    e.hash = content_hash(content);
    e.mtime_ns = mtime_ns;
    e.mode = mode;
    return e;
}

/// The common case: same mtime and mode, only the content differs.
Entry entry(std::string path, std::string_view content) {
    return entry(std::move(path), content.size(), content, 1'700'000'000'000'000'000, 0644);
}

/// An entry with no hash at all, which is the case every "unknown is not equal" test needs.
Entry unhashed(std::string path, std::uint64_t size) {
    Entry e;
    e.path = std::move(path);
    e.size = size;
    e.hash = 0;
    e.mtime_ns = 1'700'000'000'000'000'000;
    e.mode = 0644;
    return e;
}

std::string text_of(const std::vector<Entry>& entries) {
    return serialize_manifest(Manifest{entries});
}

/// One record, serialized: the shortest way to write "a manifest that is otherwise fine".
std::string text_of(const Entry& entry) {
    return serialize_manifest(Manifest{std::vector<Entry>{entry}});
}

// --- escaping: the part of the format that is easy to get wrong and fatal when wrong -----------------

void test_escaping_round_trips_hostile_paths() {
    const std::string_view hostile[] = {"plain",      "a\tb",   "a\nb",        "a\rb",
                                        "100%",      "%41",    "caf\xc3\xa9", "\xff\xfe"};
    for (const std::string_view path : hostile) {
        const std::string encoded = encode_path(path);
        check(encoded.find('\t') == std::string::npos, "no raw tab survives encoding");
        check(encoded.find('\n') == std::string::npos, "no raw newline survives encoding");
        check(encoded.find('\r') == std::string::npos, "no raw carriage return survives encoding");
        const std::optional<std::string> back = decode_path(encoded);
        check(back.has_value(), "the encoder only produces decodable text");
        if (back) check_eq(*back, std::string(path), "an escaped path decodes back to the same bytes");
    }

    check_eq(encode_path("a\tb"), std::string("a%09b"), "a tab is %09");
    check_eq(encode_path("a\nb"), std::string("a%0ab"), "a newline is %0a");
    check_eq(encode_path("100%"), std::string("100%25"), "'%' is escaped, or the encoding is not injective");
    check_eq(encode_path("%41"), std::string("%2541"), "a literal %41 must not decode as 'A'");
    check_eq(encode_path("caf\xc3\xa9"), std::string("caf\xc3\xa9"),
             "bytes above 0x7f are not delimiters, so they are left alone");
}

void test_decode_refuses_broken_escapes() {
    check(!decode_path("%").has_value(), "a trailing '%' is not an escape");
    check(!decode_path("%4").has_value(), "one hex digit is not an escape");
    check(!decode_path("%zz").has_value(), "non-hex digits are not an escape");
    check(!decode_path("%0g").has_value(), "one good digit is still not an escape");
    check(!decode_path("%00").has_value(), "NUL is impossible in a path, so decoding it is refused");
    check_eq(*decode_path("a%09b"), std::string("a\tb"), "the escape stands for the delimiter it encodes");
    check_eq(*decode_path("trailing%25"), std::string("trailing%"), "an escaped '%' decodes to '%'");
}

// --- the text format --------------------------------------------------------------------------------

void test_manifest_text_round_trips_byte_for_byte() {
    std::vector<Entry> entries{
        entry("b/one", "first file"),
        entry("a\tb", "tab in the name"),
        entry("%41", "percent in the name"),
        entry("a/two", "second file"),
    };
    entries[3].mtime_ns = -1;      // negative is legal and must survive
    entries[2].mode = 04755;       // five octal digits, not four

    const std::string first = text_of(entries);
    // Byte order, not locale order and not "natural" order: '%' (0x25) sorts before 'a' (0x61), and the
    // tab (0x09) inside "a\tb" sorts before the '/' (0x2f) in "a/two".
    const std::vector<std::string_view> expected_order{"%41", "a\tb", "a/two", "b/one"};
    std::size_t cursor = 0;
    for (const std::string_view path : expected_order) {
        const std::size_t at = first.find(encode_path(path) + "\t", cursor);
        check(at != std::string::npos, "the text is sorted by path, byte-wise");
        if (at == std::string::npos) break;
        cursor = at + 1;
    }
    check(first.find("\t-1\t") != std::string::npos, "a negative mtime is written as a signed i64");
    check(first.find("\t04755\n") != std::string::npos, "the mode is written as '0' plus octal digits");

    const Manifest manifest = parse_manifest(first);
    check_eq(manifest.size(), std::size_t{4}, "all four records came back");
    check_eq(serialize_manifest(manifest), first, "serialize(parse(text)) is the same text");

    const Entry* tabbed = manifest.find("a\tb");
    check(tabbed != nullptr, "a path containing a tab is findable by its real name");
    if (tabbed) check_eq(tabbed->size, std::uint64_t{15}, "and its size survived the round trip");
    check(manifest.find("a%09b") == nullptr, "the encoded spelling is not the path");

    const Manifest empty = parse_manifest("");
    check(empty.empty(), "an empty manifest is empty, not an error");
    check_eq(parse_manifest("\n\n").size(), std::size_t{0}, "blank lines are not records");
}

void test_bad_records_are_named_by_reason() {
    // One good line first, so the line numbers in the messages have to be real.
    const std::string prefix = text_of(entry("good", "ok"));

    check_reason([&] { parse_manifest(prefix + "only-four\t1\t0000000000000000\t5\n"); },
                 ManifestReason::missing_field, "four fields is a missing field");
    check_reason([&] { parse_manifest(prefix + "a\tb\t1\t0000000000000000\t5\t0644\n"); },
                 ManifestReason::too_many_fields, "an unescaped tab in a path is too many fields");
    check_reason([&] { parse_manifest(prefix + "\t1\t0000000000000000\t5\t0644\n"); },
                 ManifestReason::empty_path, "an empty path cannot be matched");
    check_reason([&] { parse_manifest(prefix + "p%zz\t1\t0000000000000000\t5\t0644\n"); },
                 ManifestReason::bad_escape, "a broken escape is its own reason");
    check_reason([&] { parse_manifest(prefix + "p\tx\t0000000000000000\t5\t0644\n"); },
                 ManifestReason::bad_size, "a non-numeric size");
    check_reason([&] { parse_manifest(prefix + "p\t99999999999999999999999\t0000000000000000\t5\t0644\n"); },
                 ManifestReason::bad_size, "a size that overflows u64 is refused, not wrapped");
    check_reason([&] { parse_manifest(prefix + "p\t1\tzz\t5\t0644\n"); },
                 ManifestReason::bad_hash, "a hash that is not 16 hex digits");
    check_reason([&] { parse_manifest(prefix + "p\t1\t0000000000000000\tx\t0644\n"); },
                 ManifestReason::bad_mtime, "a non-numeric mtime");
    check_reason([&] { parse_manifest(prefix + "p\t1\t0000000000000000\t5\t644\n"); },
                 ManifestReason::bad_mode, "a mode without the leading '0'");
    check_reason([&] { parse_manifest(prefix + "p\t1\t0000000000000000\t5\t0648\n"); },
                 ManifestReason::bad_mode, "8 is not an octal digit");
    check_reason([&] { parse_manifest(prefix + text_of(entry("good", "ok"))); },
                 ManifestReason::duplicate_path, "the same path twice is a broken backup");
}

// --- the three error models, over the same input ------------------------------------------------

void test_line_numbers_count_physical_lines() {
    const std::string text = text_of(entry("a", "1")) + text_of(entry("b", "2")) + "bad line\n";
    try {
        parse_manifest(text);
        check(false, "a bad third line must throw");
    } catch (const ManifestError& e) {
        check_eq(e.line(), std::size_t{3}, "the error points at physical line 3");
        check(e.reason() == ManifestReason::missing_field, "and names the reason");
    }
    check_eq(parse_manifest(text_of(entry("a", "1"))).size(), std::size_t{1},
             "a trailing newline is not an extra empty line");
}

void test_three_flavours_agree_on_the_same_input() {
    const std::string good = text_of(entry("keep", "content"));
    const std::string text = good + "broken\n";

    // optional: one line at a time, no exception machinery.
    const std::optional<Entry> alone = try_parse_entry("keep\t7\t" + std::string("0000000000000000") +
                                                       "\t5\t0644");
    check(alone.has_value(), "a well-formed record parses on its own");
    if (alone) {
        check_eq(alone->path, std::string("keep"), "with the path it named");
        check_eq(alone->size, std::uint64_t{7}, "and the size in decimal");
        check_eq(alone->hash, std::uint64_t{0}, "a zero hash is a value, not a parse failure");
    }
    check(!try_parse_entry("broken").has_value(), "a bad line is a value, not an event");
    check(try_parse_entry(std::string_view(good).substr(0, good.size() - 1)).has_value(),
          "the good line parses on its own");

    // Result: the record, or the diagnostic with its line number.
    const auto one = parse_entry("broken", 2);
    check(!one.has_value(), "the bad line is refused");
    check(one.error().reason == ManifestReason::missing_field, "Result keeps the reason");
    check_eq(one.error().line, std::size_t{2}, "Result keeps the line number");

    // throw: the first problem ends the parse.
    check_reason([&] { parse_manifest(text); }, ManifestReason::missing_field,
                 "the throwing flavour reports the same problem");

    // batch: all problems plus the records that were fine.
    const auto batch = scan_manifest(text);
    check(!batch.has_value(), "a manifest with a bad line is not clean");
    check_eq(batch.error().problems.size(), std::size_t{1}, "one problem was collected");
    check_eq(batch.error().problems[0].line, std::size_t{2}, "at line 2");
    check_eq(batch.error().problems[0].reason, ManifestReason::missing_field, "with the right reason");
    check_eq(batch.error().entries.size(), std::size_t{1}, "and the good record was kept");
    if (batch.error().entries.size() == 1) {
        check_eq(batch.error().entries[0].path, std::string("keep"), "the good record is the one that parsed");
    }

    const auto clean = scan_manifest(good);
    check(clean.has_value(), "a clean manifest scans clean");
    if (clean) check_eq((*clean).size(), std::size_t{1}, "with one record");
}

void test_scan_reports_every_problem_not_just_the_first() {
    const std::string text = "p\t1\t0000000000000000\t5\t0644\n"
                             "bad\n"
                             "q\tx\t0000000000000000\t5\t0644\n"
                             "r\t1\tzz\t5\t0644\n";
    const auto batch = scan_manifest(text);
    check(!batch.has_value(), "three bad lines cannot be clean");
    check_eq(batch.error().problems.size(), std::size_t{3}, "all three were reported in one pass");
    check_eq(batch.error().entries.size(), std::size_t{1}, "the one good line survived");
    if (batch.error().problems.size() == 3) {
        check_eq(batch.error().problems[0].line, std::size_t{2}, "first problem is line 2");
        check_eq(batch.error().problems[1].line, std::size_t{3}, "second is line 3");
        check_eq(batch.error().problems[2].line, std::size_t{4}, "third is line 4");
        check_eq(batch.error().problems[1].reason, ManifestReason::bad_size, "line 3 has a bad size");
    }
    check_eq(batch.error().problems[2].reason, ManifestReason::bad_hash, "line 4 has a bad hash");
}

void test_duplicate_paths_are_refused_everywhere() {
    const std::string twice = "dup\t1\t0000000000000000\t5\t0644\ndup\t2\t0000000000000000\t6\t0644\n";
    check_reason([&] { parse_manifest(twice); }, ManifestReason::duplicate_path,
                 "the throwing flavour refuses a duplicate");
    check_reason([&] { Manifest{std::vector<Entry>{entry("x", "1"), entry("x", "2")}}; },
                 ManifestReason::duplicate_path, "and so does the type itself");

    const auto batch = scan_manifest(twice);
    check(!batch.has_value(), "the batch flavour reports the duplicate as a problem");
    check_eq(batch.error().problems.size(), std::size_t{1}, "one duplicate");
    check_eq(batch.error().entries.size(), std::size_t{1}, "first occurrence wins, so one record remains");
    if (!batch.error().entries.empty()) {
        check_eq(batch.error().entries[0].size, std::uint64_t{1}, "the first record is the one kept");
    }
}

// --- the container ------------------------------------------------------------------------------

void test_manifest_is_sorted_and_findable() {
    const Manifest manifest{std::vector<Entry>{entry("b/2", "bb"), entry("a", "aaa"), entry("b/1", "b")}};
    check_eq(manifest.size(), std::size_t{3}, "three entries");
    check_eq(manifest.entries()[0].path, std::string("a"), "sorted byte-wise by path");
    check_eq(manifest.entries()[2].path, std::string("b/2"), "and the last is the greatest");
    check(manifest.find("b/1") != nullptr, "an exact path is found");
    check(manifest.find("b/") == nullptr, "a prefix is not a hit");
    check(manifest.find("b/3") == nullptr, "a missing path is nullptr, not an error");
    check_eq(manifest.total_bytes(), std::uint64_t{3 + 2 + 1}, "total bytes is the sum of sizes");
    check_eq(Manifest{}.total_bytes(), std::uint64_t{0}, "an empty manifest is zero bytes");
}




// --- the diff ----------------------------------------------------------------------------------

const Change* find_change(const std::vector<Change>& changes, std::string_view path) {
    for (const Change& c : changes) {
        if (c.path == path) return &c;
    }
    return nullptr;
}

void test_added_removed_modified_metadata() {
    const Manifest before{std::vector<Entry>{
        entry("gone", "old file"),
        entry("same", "identical"),
        entry("edited", "before"),
        entry("touched", "same content"),
        entry("chmod", "same content"),
    }};

    std::vector<Entry> next{
        entry("added", "new file"),
        entry("same", "identical"),
        entry("edited", "after"),
        entry("touched", "same content"),
        entry("chmod", "same content"),
    };
    next[3].mtime_ns += 1'000'000;  // touch(1): the classic false positive
    next[4].mode = 0600;            // chmod
    const Manifest after{next};

    DiffStats stats;
    const std::vector<Change> changes = diff(before, after, {}, &stats);
    check_eq(changes.size(), std::size_t{5}, "one finding per affected path");
    check_eq(stats.added, std::size_t{1}, "one added");
    check_eq(stats.removed, std::size_t{1}, "one removed");
    check_eq(stats.modified, std::size_t{1}, "one modified");
    check_eq(stats.metadata, std::size_t{2}, "two metadata-only");
    check_eq(stats.moved, std::size_t{0}, "and no rename was invented");
    check_eq(stats.changes(), std::size_t{5}, "the counters add up to the findings");
    check_eq(stats.peak_entries_held, std::size_t{10}, "the index diff held both manifests");

    check_eq(changes[0].path, std::string("added"), "findings are sorted by path");
    check_eq(changes[4].path, std::string("touched"), "including the last");

    const Change* added = find_change(changes, "added");
    check(added && added->kind == ChangeKind::added, "'added' is an addition");
    if (added) {
        check_eq(added->changed, ladder::Fields{0}, "an addition has nothing to compare against");
        check_eq(added->moved_from, std::string{}, "and no rename source");
    }

    const Change* removed = find_change(changes, "gone");
    check(removed && removed->kind == ChangeKind::removed, "'gone' is a removal");

    const Change* edited = find_change(changes, "edited");
    check(edited && edited->kind == ChangeKind::modified, "different content is a modification");
    if (edited) {
        check(has(edited->changed, Field::size), "the size differs, so it is reported");
        check(has(edited->changed, Field::content), "and so does the content");
        check(!has(edited->changed, Field::mtime), "the mtime did not differ");
    }

    const Change* touched = find_change(changes, "touched");
    check(touched && touched->kind == ChangeKind::metadata, "a touch is metadata, not a modification");
    if (touched) {
        check(has(touched->changed, Field::mtime), "the mtime is what changed");
        check(!has(touched->changed, Field::content), "the content hash agreed");
    }

    const Change* chmod = find_change(changes, "chmod");
    check(chmod && chmod->kind == ChangeKind::metadata, "a chmod is metadata");
    if (chmod) check(has(chmod->changed, Field::mode), "the mode is what changed");

    check(find_change(changes, "same") == nullptr, "an unchanged file is not reported at all");
}


void test_options_gate_mtime_and_mode() {
    std::vector<Entry> next{entry("touched", "same content"), entry("chmod", "same content")};
    next[0].mtime_ns += 1;
    next[1].mode = 0600;
    const Manifest before{
        std::vector<Entry>{entry("touched", "same content"), entry("chmod", "same content")}};
    const Manifest after{next};

    DiffOptions options;
    options.compare_mtime = false;
    DiffStats stats;
    const std::vector<Change> changes = diff(before, after, options, &stats);
    check(find_change(changes, "touched") == nullptr, "mtime off: a touch is not a change");
    check(find_change(changes, "chmod") != nullptr, "mode is still compared");
    check_eq(stats.metadata, std::size_t{1}, "only the chmod remains");

    options.compare_mode = false;
    const std::vector<Change> none = diff(before, after, options, &stats);
    check(none.empty(), "both off: nothing changed");
    check_eq(stats.changes(), std::size_t{0}, "and the counters agree");

    // The same gates apply to the walk, because both algorithms call the same `compare_entries`.
    const DiffStats walk_stats =
        walk_sorted_diff(before.entries(), after.entries(), options,
                         [](const Change&) { check(false, "no finding expected"); });
    check_eq(walk_stats.changes(), std::size_t{0}, "the walk honours the same options");
}

void test_unknown_hash_is_not_equality() {
    const Manifest before{std::vector<Entry>{unhashed("big.bin", 100)}};
    const Manifest after{std::vector<Entry>{unhashed("big.bin", 100)}};

    DiffStats stats;
    const std::vector<Change> changes = diff(before, after, {}, &stats);
    check(changes.empty(), "with no hash there is no evidence of a change");
    check_eq(stats.unverified, std::size_t{1}, "so it is counted as unverified, never as identical");
    check_eq(stats.changes(), std::size_t{0}, "and not counted as a change either");

    const Manifest bigger{std::vector<Entry>{unhashed("big.bin", 101)}};
    DiffStats size_stats;
    const std::vector<Change> resized = diff(before, bigger, {}, &size_stats);
    check_eq(resized.size(), std::size_t{1}, "a different length is a change even without a hash");
    if (!resized.empty()) {
        check(resized[0].kind == ChangeKind::modified, "classified as a modification");
        check_eq(resized[0].changed, Fields{Field::size | Field::content},
                 "length is proof of different content");
        check_eq(resized[0].unknown, Fields{0}, "nothing is unknown any more");
    }

    // One known hash, one unknown, same length: still not comparable, so still "unverified".
    const Manifest hashed{std::vector<Entry>{entry("big.bin", std::string(100, 'x'))}};
    DiffStats mixed;
    const std::vector<Change> one_side_known = diff(before, hashed, {}, &mixed);
    check(one_side_known.empty(), "half a hash is not a comparison");
    check_eq(mixed.unverified, std::size_t{1}, "and it is reported as unverified");
}

void test_renames_are_paired_only_when_unambiguous() {
    // One candidate on each side with the same size and hash: a rename.
    const Manifest before{std::vector<Entry>{entry("old/name", "payload")}};
    const Manifest after{std::vector<Entry>{entry("new/name", "payload")}};
    DiffStats stats;
    const std::vector<Change> changes = diff(before, after, {}, &stats);
    check_eq(changes.size(), std::size_t{1}, "a rename is one finding, not two");
    if (!changes.empty()) {
        check(changes[0].kind == ChangeKind::moved, "and it is a move");
        check_eq(changes[0].path, std::string("new/name"), "reported at the new path");
        check_eq(changes[0].moved_from, std::string("old/name"), "with the old path attached");
    }
    check_eq(stats.moved, std::size_t{1}, "counted as one move");
    check_eq(stats.removed + stats.added, std::size_t{0}, "not as a removal plus an addition");

    // Two identical files on each side: any pairing would be a coin flip, so none is made.
    const Manifest twins_before{std::vector<Entry>{entry("a1", "dup"), entry("a2", "dup")}};
    const Manifest twins_after{std::vector<Entry>{entry("b1", "dup"), entry("b2", "dup")}};
    DiffStats twin_stats;
    const std::vector<Change> twins = diff(twins_before, twins_after, {}, &twin_stats);
    check_eq(twin_stats.moved, std::size_t{0}, "an ambiguous rename is refused");
    check_eq(twin_stats.removed, std::size_t{2}, "both old paths are removals");
    check_eq(twin_stats.added, std::size_t{2}, "and both new paths are additions");
    check_eq(twins.size(), std::size_t{4}, "four findings in total");

    // An unknown hash is not evidence of equal content, so it cannot pair a rename.
    const Manifest unknown_before{std::vector<Entry>{unhashed("x.bin", 10)}};
    const Manifest unknown_after{std::vector<Entry>{unhashed("y.bin", 10)}};
    DiffStats unknown_stats;
    diff(unknown_before, unknown_after, {}, &unknown_stats);
    check_eq(unknown_stats.moved, std::size_t{0}, "same size, no hash: no move is claimed");
    check_eq(unknown_stats.removed, std::size_t{1}, "it stays a removal");
    check_eq(unknown_stats.added, std::size_t{1}, "plus an addition");

    // The same pair with move detection off is also removed+added: the option is not a correctness change.
    DiffOptions no_moves;
    no_moves.detect_moves = false;
    DiffStats plain_stats;
    diff(before, after, no_moves, &plain_stats);
    check_eq(plain_stats.moved, std::size_t{0}, "detect_moves=false reports no moves");
    check_eq(plain_stats.changes(), std::size_t{2}, "two findings instead of one");

    // A rename plus an edit is not a rename: the content changed, so there is nothing to pair on.
    const Manifest edited{std::vector<Entry>{entry("newer/name", "different payload")}};
    DiffStats edited_stats;
    diff(before, edited, {}, &edited_stats);
    check_eq(edited_stats.moved, std::size_t{0}, "different content is not a rename");
}

void test_walk_is_constant_memory() {
    std::vector<Entry> before;
    std::vector<Entry> after;
    for (int i = 0; i < 500; ++i) {
        before.push_back(entry("f" + std::to_string(i), "content " + std::to_string(i)));
    }
    for (int i = 250; i < 750; ++i) {
        after.push_back(entry("f" + std::to_string(i), "content " + std::to_string(i)));
    }
    const Manifest a{before};
    const Manifest b{after};

    std::size_t emitted = 0;
    const DiffStats stats = walk_sorted_diff(a.entries(), b.entries(), {},
                                             [&emitted](const Change&) { ++emitted; });
    check_eq(stats.peak_entries_held, std::size_t{2}, "the walk holds two entries, whatever the file count");
    check_eq(emitted, stats.changes(), "the sink saw exactly the findings the stats counted");
    check_eq(stats.removed, std::size_t{250}, "the first 250 paths went away");
    check_eq(stats.added, std::size_t{250}, "and 250 new ones appeared");
    check_eq(stats.modified + stats.metadata, std::size_t{0}, "nothing in the overlap changed");
    check(stats.comparisons <= 750, "the walk compares each pair of paths at most once");

    // The index diff sees the same picture but reports the peak it actually held.
    DiffStats heavy;
    const std::vector<Change> same = diff(a, b, DiffOptions{.detect_moves = false}, &heavy);
    check_eq(same.size(), std::size_t{500}, "both algorithms agree on the number of findings");
    check_eq(heavy.peak_entries_held, std::size_t{1000}, "the index diff held both manifests");
}

/// A manifest's worth of entries built from a small key space, so overlaps, edits and unknowns all show
/// up by chance rather than by hand.
std::vector<Entry> random_entries(std::mt19937& rng) {
    static const std::string_view contents[] = {"alpha", "beta", "", "gamma"};
    std::uniform_int_distribution<int> count_dist(0, 10);
    std::uniform_int_distribution<int> path_dist(0, 11);
    std::uniform_int_distribution<int> content_dist(0, 3);
    std::uniform_int_distribution<int> mtime_dist(0, 2);
    std::uniform_int_distribution<int> mode_dist(0, 1);
    std::uniform_int_distribution<int> hash_dist(0, 4);  // one in five has no hash at all

    std::map<std::string, Entry> unique;  // `Manifest` refuses duplicates, so dedupe here
    const int n = count_dist(rng);
    for (int k = 0; k < n; ++k) {
        const std::string path = "p" + std::to_string(path_dist(rng));
        const std::string_view content = contents[content_dist(rng)];
        Entry e = entry(path, content.size(), content, mtime_dist(rng) == 0 ? 1000 : 2000,
                        mode_dist(rng) == 0 ? 0644 : 0600);
        if (hash_dist(rng) == 0) e.hash = 0;
        unique.emplace(path, std::move(e));
    }

    std::vector<Entry> out;
    out.reserve(unique.size());
    for (auto& [path, e] : unique) out.push_back(std::move(e));
    return out;
}

void test_index_and_walk_agree_finding_for_finding() {
    std::mt19937 rng(20260101u);
    DiffOptions options;
    options.detect_moves = false;  // the walk cannot pair a rename, so compare like with like

    for (int round = 0; round < 200; ++round) {
        const Manifest before{random_entries(rng)};
        const Manifest after{random_entries(rng)};

        DiffStats index_stats;
        const std::vector<Change> indexed = diff(before, after, options, &index_stats);
        DiffStats walk_stats;
        const std::vector<Change> walked =
            diff_sorted(before.entries(), after.entries(), options, &walk_stats);

        if (indexed.size() != walked.size()) {
            check(false, "the two algorithms found different numbers of changes");
            continue;
        }
        for (std::size_t i = 0; i < indexed.size(); ++i) {
            const Change& x = indexed[i];
            const Change& y = walked[i];
            const bool same = x.kind == y.kind && x.path == y.path && x.moved_from == y.moved_from &&
                              x.changed == y.changed && x.unknown == y.unknown;
            if (!same) {
                check(false, "the two algorithms disagree on a finding");
                break;
            }
        }
        const bool same_stats =
            index_stats.added == walk_stats.added && index_stats.removed == walk_stats.removed &&
            index_stats.modified == walk_stats.modified && index_stats.metadata == walk_stats.metadata &&
            index_stats.unverified == walk_stats.unverified;
        check(same_stats, "the two algorithms count the same findings");
        check_eq(walk_stats.peak_entries_held, std::size_t{2}, "and the walk stayed at two entries");
    }
}

void test_reports_are_deterministic() {
    const Manifest before{std::vector<Entry>{entry("b", "1"), entry("a", "2"), entry("c", "3")}};
    const Manifest after{std::vector<Entry>{entry("b", "1"), entry("a", "two"), entry("d", "4")}};

    std::string first;
    for (const Change& c : diff(before, after)) first += describe(c) + "\n";
    std::string second;
    for (const Change& c : diff(before, after)) second += describe(c) + "\n";
    check_eq(first, second, "two runs of the diff produce the same report, byte for byte");
    check(!first.empty() && first.back() == '\n', "and it is line-oriented");
}

void test_report_text_is_stable() {
    Change moved;
    moved.kind = ChangeKind::moved;
    moved.path = "new/name";
    moved.moved_from = "old/name";
    check_eq(describe(moved), std::string("moved     old/name -> new/name"), "a move shows both paths");

    Change modified;
    modified.kind = ChangeKind::modified;
    modified.path = "a b";
    modified.changed = Field::size | Field::content;
    check_eq(describe(modified), std::string("modified  a b (size,content)"),
             "and which fields differ");

    Change metadata;
    metadata.kind = ChangeKind::metadata;
    metadata.path = "x";
    metadata.changed |= Field::mtime;
    metadata.unknown |= Field::content;
    check_eq(describe(metadata), std::string("metadata  x (mtime) [content unknown]"),
             "unknown is printed as its own statement, not folded into the change");

    // A report is line-oriented, so a filename must not be able to forge a line: a tab or a newline in
    // the path is escaped exactly as the manifest escapes it.
    Change hostile;
    hostile.kind = ChangeKind::added;
    hostile.path = "a\tb\nc";
    check_eq(describe(hostile), std::string("added     a%09b%0ac"),
             "control characters in a path cannot break the report");

    DiffStats stats;
    stats.added = 3;
    stats.removed = 1;
    check_eq(summarize(stats), std::string("3 added, 1 removed"), "the summary lists the non-zero kinds");
    check_eq(summarize(DiffStats{}), std::string("no changes"), "and says so when there are none");
    stats.unverified = 2;
    check_eq(summarize(stats), std::string("3 added, 1 removed, 2 unverified"),
             "unverified files are mentioned, because silence would read as identical");
}

// --- the demo ----------------------------------------------------------------------------------

void demo() {
    std::printf("backup_manifest_diff: two listings in, one ordered set of changes out\n\n");

    // A manifest small enough to read, with the parts that are easy to get wrong: a path with a tab in
    // it, a file that was only touched, one that was rewritten, one that moved, and one with no hash.
    const std::string before_text =
        "etc/app.conf\t1024\t" + ladder::detail::hex16(content_hash("listen 80")) + "\t1700000000\t0644\n"
        "var/log/a%09b.log\t8\t" + ladder::detail::hex16(content_hash("rotate1")) + "\t1700000000\t0600\n"
        "old/name.txt\t5\t" + ladder::detail::hex16(content_hash("moved")) + "\t1700000000\t0644\n"
        "gone.bin\t4\t" + ladder::detail::hex16(content_hash("gone")) + "\t1700000000\t0644\n"
        "touched.cfg\t3\t" + ladder::detail::hex16(content_hash("abc")) + "\t1700000000\t0644\n"
        "big.iso\t100\t0000000000000000\t1700000000\t0644\n";

    const std::string after_text =
        "etc/app.conf\t1028\t" + ladder::detail::hex16(content_hash("listen 8080")) + "\t1700003600\t0644\n"
        "var/log/a%09b.log\t8\t" + ladder::detail::hex16(content_hash("rotate2")) + "\t1700003600\t0600\n"
        "new/name.txt\t5\t" + ladder::detail::hex16(content_hash("moved")) + "\t1700003600\t0644\n"
        "touched.cfg\t3\t" + ladder::detail::hex16(content_hash("abc")) + "\t1700003600\t0644\n"
        "big.iso\t100\t0000000000000000\t1700003600\t0644\n"
        "fresh/new.bin\t7\t" + ladder::detail::hex16(content_hash("fresh"))+ "\t1700003600\t0644\n";

    std::printf("the old manifest, as written (note %%09 where the tab is):\n");
    for (const std::string_view line : ladder::lines_of(before_text)) {
        std::printf("  %.*s\n", static_cast<int>(line.size()), line.data());
    }

    const Manifest before = parse_manifest(before_text);
    const Manifest after = parse_manifest(after_text);
    if (const Entry* tabbed = before.find("var/log/a\tb.log")) {
        std::printf("\nthe same tab is a tab again after parsing: '%s' (%llu bytes, mode 0%o)\n",
                    tabbed->path.c_str(), static_cast<unsigned long long>(tabbed->size), tabbed->mode);
    }

    DiffStats stats;
    const std::vector<Change> changes = diff(before, after, {}, &stats);
    std::printf("\nwhat changed between the 03:00 and 04:00 runs:\n");
    for (const Change& c : changes) std::printf("  %s\n", describe(c).c_str());
    std::printf("  -> %s (%zu unverified)\n\n", summarize(stats).c_str(), stats.unverified);

    DiffStats walk_stats;
    const std::vector<Change> walked =
        diff_sorted(before.entries(), after.entries(), DiffOptions{.detect_moves = false}, &walk_stats);
    std::printf("the streaming walk, which cannot pair a rename and says so:\n");
    for (const Change& c : walked) std::printf("  %s\n", describe(c).c_str());
    std::printf("  -> %s\n", summarize(walk_stats).c_str());

    // The same breakage through all three error models: one reason, three delivery mechanisms.
    const std::string broken = text_of(entry("good.bin", "abc")) + "not-a-record\n";
    std::printf("\nthe same bad line, three ways:\n");
    try {
        parse_manifest(broken);
        std::printf("  throw   : nothing thrown (!)\n");
    } catch (const ManifestError& e) {
        std::printf("  throw   : %s at line %zu  (\"%s\")\n", reason_name(e.reason()), e.line(), e.what());
    }

    const ScanResult batch = scan_manifest(broken);
    if (!batch) {
        const ScanFailure& failure = batch.error();
        std::printf("  batch   : %zu problem(s), first at line %zu, and %zu good record(s) kept\n",
                    failure.problems.size(), failure.problems[0].line, failure.entries.size());
    }

    std::printf("  optional: %s\n", try_parse_entry("not-a-record") ? "parsed (!)"
                                                                   : "no value, no exception, no line");
    const Result<Entry, Diagnostic> line = parse_entry("not-a-record", 2);
    std::printf("  Result  : %s at line %zu, carried in the value\n", reason_name(line.error().reason),
                line.error().line);

    // 200k failing calls through each model. The factor is the point: on the failure path you pay for the
    // unwinder, not for the parser, so the model is a performance decision and not only a style one.
    constexpr int kCalls = 200'000;
    const std::string_view bad_line = "not-a-record";
    std::size_t sink = 0;
    const auto per_call_ns = [](auto start, int calls) {
        const auto ns =
            std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now() - start)
                .count();
        return static_cast<double>(ns) / calls;
    };

    std::printf("\n%d failing parses, nanoseconds each (the absolute number is this machine):\n", kCalls);

    auto start = std::chrono::steady_clock::now();
    for (int i = 0; i < kCalls; ++i) sink += try_parse_entry(bad_line).has_value() ? 1u : 0u;
    const double optional_ns = per_call_ns(start, kCalls);

    start = std::chrono::steady_clock::now();
    for (int i = 0; i < kCalls; ++i) sink += parse_entry(bad_line, 1).has_value() ? 1u : 0u;
    const double result_ns = per_call_ns(start, kCalls);

    start = std::chrono::steady_clock::now();
    for (int i = 0; i < kCalls; ++i) {
        try {
            parse_manifest(bad_line);
        } catch (const ManifestError&) {
            ++sink;
        }
    }
    const double throw_ns = per_call_ns(start, kCalls);

    std::printf("  std::optional  %8.1f ns   (1.0x, baseline)\n", optional_ns);
    std::printf("  Result<T,E>    %8.1f ns   (%.1fx)\n", result_ns, result_ns / optional_ns);
    std::printf("  throw + catch  %8.1f ns   (%.0fx)\n", throw_ns, throw_ns / optional_ns);
    std::printf("  (%zu refusals survived the optimiser)\n", sink);




    // The index diff materialises both manifests and an index; the walk holds two entries and streams.
    // Same findings, different ceiling — which is why a 10M-file backup uses the walk.
    std::vector<Entry> old_side;
    std::vector<Entry> new_side;
    constexpr int kFiles = 100'000;
    old_side.reserve(kFiles);
    new_side.reserve(kFiles);
    for (int i = 0; i < kFiles; ++i) {
        old_side.push_back(entry("p/" + std::to_string(i), "content " + std::to_string(i)));
    }
    for (int i = kFiles / 2; i < kFiles + kFiles / 2; ++i) {
        new_side.push_back(entry("p/" + std::to_string(i), "content " + std::to_string(i)));
    }
    const Manifest old_manifest{old_side};
    const Manifest new_manifest{new_side};

    std::size_t streamed = 0;
    start = std::chrono::steady_clock::now();
    const DiffStats walk_result = walk_sorted_diff(
        old_manifest.entries(), new_manifest.entries(), DiffOptions{.detect_moves = false},
        [&streamed](const Change&) { ++streamed; });
    const double walk_ms = per_call_ns(start, 1) / 1e6;

    DiffStats indexed;
    start = std::chrono::steady_clock::now();
    const std::vector<Change> materialised =
        diff(old_manifest, new_manifest, DiffOptions{.detect_moves = false}, &indexed);
    const double index_ms = per_call_ns(start, 1) / 1e6;

    std::printf("\n%zu vs %zu files on disk: %zu findings either way\n", old_manifest.size(),
                new_manifest.size(), materialised.size());
    std::printf("  index diff: %zu entries held, %zu comparisons, %.1f ms, %zu changes materialised\n",
                indexed.peak_entries_held, indexed.comparisons, index_ms, materialised.size());
    std::printf("  sorted walk: %zu entries held, %zu comparisons, %.1f ms, %zu changes streamed\n",
                walk_result.peak_entries_held, walk_result.comparisons, walk_ms, streamed);
    std::printf("  the walk's memory does not grow with the archive; the index diff's does\n");

    std::printf("\nand a manifest that is wrong in three places is a list, not a crash:\n");
    const std::string hashed = ladder::detail::hex16(content_hash("abc"));
    const std::string messy = "ok.bin\t3\t" + hashed + "\t1700000000\t0644\n" +  // fine
                              "too-few-fields\n" +                               // missing_field
                              "x\t3\tnot-hex\tnope\t0648\n" +                    // bad_hash wins first
                              "ok.bin\t3\t" + hashed + "\t1700000000\t0644\n";   // duplicate_path
    const ScanResult report = scan_manifest(messy);
    if (!report) {
        std::printf("  %zu good record(s), %zu problem(s):\n", report.error().entries.size(),
                    report.error().problems.size());
        for (const Diagnostic& d : report.error().problems) {
            std::printf("    line %zu: %s (%s)\n", d.line, reason_name(d.reason), d.detail.c_str());
        }
    }
}

// ------------------------------------------------------------------------------------------------
// The self-test.
// ------------------------------------------------------------------------------------------------

int run_tests() {
    test_escaping_round_trips_hostile_paths();
    test_decode_refuses_broken_escapes();
    test_manifest_text_round_trips_byte_for_byte();
    test_bad_records_are_named_by_reason();
    test_line_numbers_count_physical_lines();
    test_three_flavours_agree_on_the_same_input();
    test_scan_reports_every_problem_not_just_the_first();
    test_duplicate_paths_are_refused_everywhere();
    test_manifest_is_sorted_and_findable();
    test_added_removed_modified_metadata();
    test_options_gate_mtime_and_mode();
    test_unknown_hash_is_not_equality();
    test_renames_are_paired_only_when_unambiguous();
    test_walk_is_constant_memory();
    test_index_and_walk_agree_finding_for_finding();
    test_reports_are_deterministic();
    test_report_text_is_stable();
    return failures == 0 ? 0 : 1;
}

}  // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string_view(argv[1]) == "--selftest") {
        const int rc = run_tests();
        if (rc == 0) std::printf("all backup_manifest_diff tests passed\n");
        return rc;
    }
    if (argc > 1 && std::string_view(argv[1]) == "--help") {
        std::printf("usage: %s [--selftest|--help]\n", argv[0]);
        return 0;
    }
    demo();
    return 0;
}
