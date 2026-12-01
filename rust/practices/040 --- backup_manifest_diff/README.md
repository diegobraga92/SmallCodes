# 040 · Backup manifest diff

Two manifests in, one ordered set of changes out — with the decisions that make a backup verifier honest:
escaped paths, a sorted-and-unique invariant, renames paired only on unambiguous evidence, and an unknown
hash that is never treated as agreement.

## Problem

- The format is one record per line, tab-separated, with the path percent-escaped (`%25`, `%09`, `%0a`,
  `%0d`): `path \t size \t hash \t mtime \t mode`, where `hash` is exactly 16 hex digits (`0` = not computed).
- `Manifest::parse(&str)` establishes both invariants in one place: **sorted by path** and **one entry per
  path**. A duplicate is an error naming the line and the first occurrence, because a duplicated path is a
  broken backup rather than a merge opportunity.
- `to_text()` writes the format back; `parse(&to_text())` is the identity, including paths containing a tab, a
  newline, a carriage return or a literal `%41`.
- `diff(&after)` returns `Vec<Change>` sorted by path: `Added`, `Removed`, `Modified { before, after, unknown }`,
  `Moved { before, after }`.
- A rename is paired only when size *and* a **known** hash match, exactly one candidate exists on each side.
  Two identical files on each side are a coin flip, so they come back as removed+added.
- `Modified { unknown: true }` marks a comparison where at least one hash was not computed: the diff says
  what it could not verify instead of silently reporting "unchanged".

## Interface

```rust
pub struct Entry { pub path: String, pub size: u64, pub hash: u64, pub mtime: i64, pub mode: u32 }
impl Entry { pub fn hash_known(&self) -> bool; }

pub enum Change {
    Added(Entry),
    Removed(Entry),
    Modified { before: Entry, after: Entry, unknown: bool },
    Moved { before: Entry, after: Entry },
}
impl Change { pub fn path(&self) -> &str; }

pub struct ManifestError { pub line: usize, pub kind: ParseKind }
pub enum ParseKind {
    WrongFieldCount { found: usize }, BadEscape { at: usize }, BadSize, BadHash, BadMtime, BadMode,
    DuplicatePath { first_seen_on_line: usize },
}

pub struct Manifest { /* sorted, unique entries */ }
impl Manifest {
    pub fn empty() -> Self;
    pub fn parse(text: &str) -> Result<Self, ManifestError>;
    pub fn to_text(&self) -> String;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn entries(&self) -> &[Entry];
    pub fn find(&self, path: &str) -> Option<&Entry>;   // binary search
    pub fn diff(&self, after: &Self) -> Vec<Change>;
}
```

## Why this design

1. **The escape is part of the wire format, not a nicety.** A Linux path may contain a tab or a newline; a
   manifest written with raw tabs cannot be read back, and the failure appears as "line 9 has six fields"
   rather than "the path was never representable". The round-trip test pushes `with\ttab`, `with\nnewline`,
   `with\rcarriage`, `percent%41` and a trailing `100%` through it, because those are the paths that break the
   naive version.
2. **Parse once, and let the type carry the invariants.** `Manifest` cannot be built unsorted or with a
   duplicate, so `find` is a binary search and `diff` is a single pass over two sorted sequences. The same
   "parse, don't validate" move as `Reader` in item 039.
3. **Every parse error carries the line number *and* the field.** `BadHash` on line 4172 is actionable;
   "bad manifest" is not. `DuplicatePath` even reports the line of the first occurrence, so an operator can
   look at both.
4. **One diff, with its memory cost stated.** `diff` indexes the right-hand side in a `HashMap<&str, &Entry>`
   so a rename can be paired — O(m) extra memory. A two-pointer walk over the sorted manifests would be O(1)
   memory and could only report a rename as removed+added, because pairing is a global decision. Naming the
   trade is the difference between a documented design and a surprise.
5. **Renames need unambiguous evidence, and ambiguity is explicitly refused.** Same size *and* same known
   hash, exactly one candidate on each side: `an_ambiguous_rename_is_not_paired` puts two identical files on
   each side and asserts four changes rather than two guesses.
6. **An unknown hash is not evidence of equality.** `hash == 0` means "not computed", so `same_content`
   requires both sides to know their hash — otherwise the entry is `Modified { unknown: true }`. The demo
   prints exactly that line, which is what a verifier has to do: say "I could not check this" rather than
   pass it.
7. **`Change::path()` is what makes the output sortable.** Sorting by the *after* path (or the only path there
   is) gives a stable order for a diff report, which is what makes two runs comparable and a golden file
   usable.
8. **Empty is legal, everywhere.** An empty manifest is a valid backup of an empty directory, `Manifest::empty()`
   diffs to nothing, and `parse("")` succeeds. A format whose empty case is an error forces every caller to
   special-case the first run.

## Complexity

| operation | cost |
|---|---|
| `parse` | O(n log n): one line pass plus the sort; a `HashMap` for duplicate detection |
| `to_text` | O(total bytes) with one `String` |
| `find` | O(log n) — the payoff for the sorted invariant |
| `diff` | O(n + m) expected for the path pass, plus O(m) memory for the index, plus O(k log k) to sort the changes |
| rename pairing | O(removed × added) in the worst case, O(removed + added) when hashes are distinct |
| memory | one `Entry` per path (a `String` plus four scalars) and one index entry per remaining path |

For a million-file backup the index is the expensive part: roughly 24 bytes per entry plus the borrowed path.
The O(1)-memory variant exists and is one function away; it just cannot pair renames, and this item chose
pairing.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Writing paths with raw tabs | a path containing a tab makes the line unparseable, and the error blames the field count | `paths_with_tabs_newlines_and_percent_round_trip` |
| Not escaping `%` | `%41` in a path becomes `A` on the next read | same test (`percent%41`, `100%`) |
| Keeping duplicates from a broken backup | two entries for one path, and the diff picks whichever the map kept | `a_duplicate_path_is_an_error_with_both_line_numbers` |
| Unsorted entries | `find` cannot binary-search, and the diff's order depends on the file order | `entries_are_sorted_and_found_by_binary_search` |
| Pairing any two same-size files | a diff reports a rename that never happened | `an_ambiguous_rename_is_not_paired` (four changes, zero moves) |
| Treating hash `0` as a match | a file that was never hashed is reported unchanged | `an_unknown_hash_is_not_evidence` (`Modified { unknown: true }`) |
| Treating hash `0` as a rename signal | two unhashed same-size files get paired | same test (removed + added) |
| A generic parse error | an operator cannot find the line that broke the backup | `malformed_fields_are_named_one_by_one` (six distinct kinds) |
| A mode parsed as decimal | `0644` becomes 644 (decimal) instead of 420 (octal), and every permission diff is wrong | same test (`644` without the leading `0` is rejected) |

## Follow-ups

- **A streaming diff** for the million-file case: two sorted iterators with a `peekable` and no index, dropping
  rename pairing (or pairing only exact neighbours). The trade is already named in *Complexity*.
- **A real hash** (`blake3`, `sha2`) instead of a 64-bit `u64`: the type is deliberately small so the diff logic
  is the subject, but the `hash_known()` boundary is exactly where a wider digest would slot in.
- **`impl Display for Change`** so `println!("{change}")` prints the one-line report the demo hand-rolls.

## Drills

**S11 · Files, formats and round-trips.** The drill is "encode it, decode it, and prove the identity", and this
item is that with the awkward inputs included. Exercise: add a path that is valid UTF-8 but contains an emoji
and a `\0`-adjacent control character, decide whether the format stores bytes or text, and write the test that
pins the decision. Then break the escape on purpose (stop escaping `%`) and confirm the round-trip test fails
on `percent%41` — a one-character change with a two-line failure, which is what a format test is for.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The format is item 032 of the
C++ ladder's, rewritten with Rust's `Result`, `HashMap` and borrowed paths. Written for this item: the
`ParseKind` enum with positions, the `unknown` flag on `Modified`, the ambiguity check on rename pairing, and the
nine tests — including the escape round-trip and the two "unknown hash is not evidence" cases.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
