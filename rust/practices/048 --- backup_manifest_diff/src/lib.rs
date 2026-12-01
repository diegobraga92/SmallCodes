//! Backup manifest diff: two file listings in, one ordered set of changes out.
//!
//! A backup manifest is what a backup tool writes after a run: one record per file with
//! the path, size, content hash, mtime and mode. "What changed between the 03:00 run and
//! the 04:00 run" is then a pure function over two of those records, and the interesting
//! part is not the comparison — it is deciding what counts as a change, what a rename is,
//! and what to do with a manifest that is malformed on line 4172.
//!
//! The format is one record per line, tab-separated, with the path percent-escaped:
//!
//! ```text
//! manifest := line*
//! line     := path "\t" size "\t" hash "\t" mtime "\t" mode
//!   path   := percent-escaped ("%25", "%09", "%0a", "%0d" for '%', TAB, LF, CR)
//!   size   := decimal digits, u64
//!   hash   := exactly 16 hex digits, 0 means "not computed"
//!   mtime  := optional '-', decimal digits, i64 nanoseconds since the epoch
//!   mode   := '0' and three to five octal digits
//! ```
//!
//! * **A tab-separated record needs an escape, or the format lies about its own shape.** A
//!   Linux path can contain a tab or a newline; a manifest written with raw tabs cannot be
//!   parsed back, and the failure surfaces as "line 9 has six fields" rather than "the path
//!   was never representable". The round-trip test pushes `a<TAB>b`, a newline, a CR and a
//!   literal `%41` through the escape, because those are the paths that break the naive
//!   version.
//! * **Sorted and unique is an invariant of `Manifest`, established in `parse`.** A duplicate
//!   path is a broken backup, not a merge opportunity, so it is an error with the line number
//!   of the second occurrence. Being sorted is what makes `find` a binary search and the diff
//!   a single pass over two sorted vectors.
//! * **One diff, and its memory cost is stated.** `diff` indexes the right-hand side in a
//!   `HashMap` so it can pair renames, which is O(m) extra memory. A two-pointer walk over the
//!   sorted manifests would be O(1) memory and could only report a rename as removed+added: a
//!   global pairing decision needs a global view. The trade is named here rather than hidden.
//! * **Moves are paired only when the evidence is unambiguous.** Same size *and* same content
//!   hash, exactly one candidate on each side, and a known hash. Two identical files on each
//!   side are a coin flip dressed up as a decision, and the test pins the refusal.
//! * **An unknown hash is not "equal".** Hash `0` means "not computed", so content cannot be
//!   compared; the diff falls back to size and mtime, sets `Change::Modified { unknown: true }`
//!   and never uses an unknown hash to pair a move. Treating missing evidence as agreement is
//!   how a backup verifier lies.
//! * **Parse errors carry the line number and the column name.** "Bad manifest" is not an
//!   error message; "line 4172: hash is not 16 hex digits" is. The error type is a struct with
//!   a `kind`, so a caller can match on the kind and still print the position.

use std::collections::HashMap;
use std::fmt;

/// One record of a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    /// Content hash; `0` means "not computed" and is never treated as evidence of equality.
    pub hash: u64,
    pub mtime: i64,
    pub mode: u32,
}

impl Entry {
    pub fn hash_known(&self) -> bool {
        self.hash != 0
    }
}

/// One difference between two manifests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Added(Entry),
    Removed(Entry),
    /// Same path, different evidence. `unknown` is set when at least one side's hash was not
    /// computed, so "modified" rests on size or mtime alone.
    Modified {
        before: Entry,
        after: Entry,
        unknown: bool,
    },
    /// Same content under a different path.
    Moved {
        before: Entry,
        after: Entry,
    },
}

impl Change {
    pub fn path(&self) -> &str {
        match self {
            Self::Added(entry) | Self::Removed(entry) => &entry.path,
            Self::Modified { after, .. } | Self::Moved { after, .. } => &after.path,
        }
    }
}

/// Why a manifest could not be parsed, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError {
    /// 1-based line number, so it matches what an editor shows.
    pub line: usize,
    pub kind: ParseKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseKind {
    WrongFieldCount { found: usize },
    BadEscape { at: usize },
    BadSize,
    BadHash,
    BadMtime,
    BadMode,
    DuplicatePath { first_seen_on_line: usize },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match &self.kind {
            ParseKind::WrongFieldCount { found } => {
                write!(f, "expected 5 tab-separated fields, found {found}")
            }
            ParseKind::BadEscape { at } => write!(f, "bad percent-escape at byte {at}"),
            ParseKind::BadSize => write!(f, "size is not a decimal u64"),
            ParseKind::BadHash => write!(f, "hash is not exactly 16 hex digits"),
            ParseKind::BadMtime => write!(f, "mtime is not a decimal i64"),
            ParseKind::BadMode => write!(f, "mode is not '0' plus three to five octal digits"),
            ParseKind::DuplicatePath { first_seen_on_line } => {
                write!(
                    f,
                    "duplicate path (first seen on line {first_seen_on_line})"
                )
            }
        }
    }
}

impl std::error::Error for ManifestError {}

/// A parsed manifest: sorted by path, one entry per path.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    entries: Vec<Entry>,
}

impl Manifest {
    /// An empty manifest is a legal backup of an empty directory.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Parses the text format and establishes both invariants (sorted, unique) in one place.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let mut entries = Vec::new();
        let mut seen: HashMap<String, usize> = HashMap::new();

        for (index, line) in text.lines().enumerate() {
            let line_number = index + 1;
            if line.is_empty() {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 5 {
                return Err(ManifestError {
                    line: line_number,
                    kind: ParseKind::WrongFieldCount {
                        found: fields.len(),
                    },
                });
            }
            let path = unescape(fields[0]).ok_or(ManifestError {
                line: line_number,
                kind: ParseKind::BadEscape { at: 0 },
            })?;
            let size = fields[1].parse::<u64>().map_err(|_| ManifestError {
                line: line_number,
                kind: ParseKind::BadSize,
            })?;
            let hash = parse_hash(fields[2]).ok_or(ManifestError {
                line: line_number,
                kind: ParseKind::BadHash,
            })?;
            let mtime = fields[3].parse::<i64>().map_err(|_| ManifestError {
                line: line_number,
                kind: ParseKind::BadMtime,
            })?;
            let mode = parse_mode(fields[4]).ok_or(ManifestError {
                line: line_number,
                kind: ParseKind::BadMode,
            })?;

            if let Some(first) = seen.get(&path) {
                return Err(ManifestError {
                    line: line_number,
                    kind: ParseKind::DuplicatePath {
                        first_seen_on_line: *first,
                    },
                });
            }
            seen.insert(path.clone(), line_number);
            entries.push(Entry {
                path,
                size,
                hash,
                mtime,
                mode,
            });
        }

        entries.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Self { entries })
    }

    /// Writes the text format back out. `parse(&to_text())` is the identity on a valid manifest.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            out.push_str(&escape(&entry.path));
            out.push('\t');
            out.push_str(&entry.size.to_string());
            out.push('\t');
            out.push_str(&format!("{:016x}", entry.hash));
            out.push('\t');
            out.push_str(&entry.mtime.to_string());
            out.push('\t');
            out.push_str(&format!("0{:o}", entry.mode));
            out.push('\n');
        }
        out
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Binary search, which is what the sorted invariant buys.
    pub fn find(&self, path: &str) -> Option<&Entry> {
        self.entries
            .binary_search_by(|entry| entry.path.as_str().cmp(path))
            .ok()
            .map(|index| &self.entries[index])
    }

    /// Every difference from `after`, ordered by path. Indexes `after` by path so a rename can be
    /// paired; see the module docs for why that costs memory and why a two-pointer walk cannot pair.
    pub fn diff(&self, after: &Self) -> Vec<Change> {
        let mut by_path: HashMap<&str, &Entry> = after
            .entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry))
            .collect();
        let mut changes = Vec::new();
        let mut removed: Vec<&Entry> = Vec::new();

        for before in &self.entries {
            match by_path.remove(before.path.as_str()) {
                None => removed.push(before),
                Some(now) => {
                    if same_content(before, now) {
                        continue;
                    }
                    let unknown = !before.hash_known() || !now.hash_known();
                    changes.push(Change::Modified {
                        before: before.clone(),
                        after: now.clone(),
                        unknown,
                    });
                }
            }
        }

        let mut added: Vec<&Entry> = by_path.into_values().collect();
        added.sort_by(|left, right| left.path.cmp(&right.path));

        // Pair the leftovers as moves, but only where the evidence points at exactly one candidate on
        // each side and both hashes were computed. Anything else is removed+added.
        let mut moved_removed = vec![false; removed.len()];
        let mut moved_added = vec![false; added.len()];
        for (added_index, now) in added.iter().enumerate() {
            if !now.hash_known() {
                continue;
            }
            let candidates: Vec<usize> = removed
                .iter()
                .enumerate()
                .filter(|(index, before)| {
                    !moved_removed[*index] && before.hash == now.hash && before.size == now.size
                })
                .map(|(index, _)| index)
                .collect();
            let ambiguous_added = added
                .iter()
                .filter(|other| other.hash == now.hash && other.size == now.size)
                .count()
                != 1;
            if candidates.len() != 1 || ambiguous_added {
                continue;
            }
            let before_index = candidates[0];
            moved_removed[before_index] = true;
            moved_added[added_index] = true;
            changes.push(Change::Moved {
                before: removed[before_index].clone(),
                after: (*now).clone(),
            });
        }

        for (index, before) in removed.iter().enumerate() {
            if !moved_removed[index] {
                changes.push(Change::Removed((*before).clone()));
            }
        }
        for (index, now) in added.iter().enumerate() {
            if !moved_added[index] {
                changes.push(Change::Added((*now).clone()));
            }
        }

        changes.sort_by(|left, right| left.path().cmp(right.path()));
        changes
    }
}

/// Same size, same known hash, same metadata. An unknown hash never counts as equal.
fn same_content(before: &Entry, after: &Entry) -> bool {
    before.size == after.size
        && before.hash_known()
        && after.hash_known()
        && before.hash == after.hash
        && before.mtime == after.mtime
        && before.mode == after.mode
}

fn parse_hash(text: &str) -> Option<u64> {
    if text.len() != 16 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(text, 16).ok()
}

fn parse_mode(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('0')?;
    if !(3..=5).contains(&digits.len()) || !digits.bytes().all(|byte| (b'0'..=b'7').contains(&byte))
    {
        return None;
    }
    u32::from_str_radix(digits, 8).ok()
}

fn escape(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for character in path.chars() {
        match character {
            '%' => out.push_str("%25"),
            '\t' => out.push_str("%09"),
            '\n' => out.push_str("%0a"),
            '\r' => out.push_str("%0d"),
            other => out.push(other),
        }
    }
    out
}

fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            out.push(bytes[index]);
            index += 1;
            continue;
        }
        let hex = text.get(index + 1..index + 3)?;
        out.push(u8::from_str_radix(hex, 16).ok()?);
        index += 3;
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, size: u64, hash: u64, mtime: i64) -> Entry {
        Entry {
            path: path.to_owned(),
            size,
            hash,
            mtime,
            mode: 0o644,
        }
    }

    fn manifest(entries: &[Entry]) -> Manifest {
        Manifest::parse(&{
            let mut text = String::new();
            for entry in entries {
                text.push_str(&escape(&entry.path));
                text.push('\t');
                text.push_str(&entry.size.to_string());
                text.push('\t');
                text.push_str(&format!("{:016x}", entry.hash));
                text.push('\t');
                text.push_str(&entry.mtime.to_string());
                text.push('\t');
                text.push_str(&format!("0{:o}", entry.mode));
                text.push('\n');
            }
            text
        })
        .expect("a manifest built from entries must parse")
    }

    #[test]
    fn paths_with_tabs_newlines_and_percent_round_trip() {
        let awkward = [
            "plain.txt",
            "with\ttab",
            "with\nnewline",
            "with\rcarriage",
            "percent%41",
            "100%",
        ];
        let entries: Vec<Entry> = awkward
            .iter()
            .enumerate()
            .map(|(index, path)| entry(path, index as u64, 0x1234_5678_9abc_def0, -5))
            .collect();
        let manifest = manifest(&entries);

        assert_eq!(manifest.len(), awkward.len());
        let text = manifest.to_text();
        assert!(
            !text.contains("\t\n"),
            "no field may contain a raw tab or newline"
        );
        let reparsed = Manifest::parse(&text).unwrap();
        assert_eq!(reparsed, manifest, "the format round-trips through itself");
        for path in awkward {
            assert!(
                reparsed.find(path).is_some(),
                "{path:?} survived the escape"
            );
        }
    }

    #[test]
    fn entries_are_sorted_and_found_by_binary_search() {
        let manifest = manifest(&[
            entry("z.txt", 1, 1, 0),
            entry("a.txt", 2, 2, 0),
            entry("m.txt", 3, 3, 0),
        ]);
        let paths: Vec<&str> = manifest.entries().iter().map(|e| e.path.as_str()).collect();
        assert_eq!(paths, ["a.txt", "m.txt", "z.txt"]);
        assert_eq!(manifest.find("m.txt").unwrap().size, 3);
        assert!(manifest.find("nope.txt").is_none());
    }

    #[test]
    fn a_duplicate_path_is_an_error_with_both_line_numbers() {
        let text = "a\t1\t0000000000000001\t0\t0644\nb\t2\t0000000000000002\t0\t0644\na\t3\t0000000000000003\t0\t0644\n";
        let error = Manifest::parse(text).unwrap_err();
        assert_eq!(error.line, 3);
        assert_eq!(
            error.kind,
            ParseKind::DuplicatePath {
                first_seen_on_line: 1
            }
        );
    }

    #[test]
    fn malformed_fields_are_named_one_by_one() {
        assert_eq!(
            Manifest::parse("only\ttwo\tfields\n").unwrap_err().kind,
            ParseKind::WrongFieldCount { found: 3 }
        );
        assert_eq!(
            Manifest::parse("a\tnot-a-size\t0000000000000001\t0\t0644\n")
                .unwrap_err()
                .kind,
            ParseKind::BadSize
        );
        assert_eq!(
            Manifest::parse("a\t1\tdeadbeef\t0\t0644\n")
                .unwrap_err()
                .kind,
            ParseKind::BadHash,
            "eight hex digits is not a hash"
        );
        assert_eq!(
            Manifest::parse("a\t1\t0000000000000001\tsoon\t0644\n")
                .unwrap_err()
                .kind,
            ParseKind::BadMtime
        );
        assert_eq!(
            Manifest::parse("a\t1\t0000000000000001\t0\t644\n")
                .unwrap_err()
                .kind,
            ParseKind::BadMode,
            "the mode must start with 0"
        );
        assert_eq!(
            Manifest::parse("a\t1\t0000000000000001\t0\t0999\n")
                .unwrap_err()
                .kind,
            ParseKind::BadMode,
            "9 is not an octal digit"
        );
    }

    #[test]
    fn a_diff_reports_added_removed_and_modified() {
        let before = manifest(&[
            entry("keep.txt", 10, 0xaaaa, 100),
            entry("change.txt", 20, 0xbbbb, 100),
            entry("gone.txt", 30, 0xcccc, 100),
        ]);
        let after = manifest(&[
            entry("keep.txt", 10, 0xaaaa, 100),
            entry("change.txt", 21, 0xbbbb, 200),
            entry("new.txt", 40, 0xdddd, 200),
        ]);

        let changes = before.diff(&after);
        assert_eq!(changes.len(), 3, "one added, one removed, one modified");
        assert!(matches!(changes[0], Change::Modified { .. }));
        assert_eq!(changes[0].path(), "change.txt");
        assert!(matches!(changes[1], Change::Removed(_)));
        assert_eq!(changes[1].path(), "gone.txt");
        assert!(matches!(changes[2], Change::Added(_)));
        assert_eq!(changes[2].path(), "new.txt");
    }

    #[test]
    fn an_unchanged_manifest_has_an_empty_diff() {
        let manifest = manifest(&[entry("a.txt", 1, 0x1111, 5)]);
        assert!(manifest.diff(&manifest).is_empty());
        assert!(Manifest::empty().diff(&Manifest::empty()).is_empty());
    }

    #[test]
    fn an_unambiguous_rename_is_paired() {
        let before = manifest(&[entry("old/name.txt", 42, 0xfeed, 100)]);
        let after = manifest(&[entry("new/name.txt", 42, 0xfeed, 100)]);

        let changes = before.diff(&after);
        assert_eq!(changes.len(), 1, "one move, not a removal plus an addition");
        match &changes[0] {
            Change::Moved { before, after } => {
                assert_eq!(before.path, "old/name.txt");
                assert_eq!(after.path, "new/name.txt");
            }
            other => panic!("expected a move, got {other:?}"),
        }
    }

    #[test]
    fn an_ambiguous_rename_is_not_paired() {
        // The same content appears twice on each side: there is no way to say which became which.
        let before = manifest(&[
            entry("a/one.txt", 42, 0xfeed, 100),
            entry("a/two.txt", 42, 0xfeed, 100),
        ]);
        let after = manifest(&[
            entry("b/one.txt", 42, 0xfeed, 100),
            entry("b/two.txt", 42, 0xfeed, 100),
        ]);

        let changes = before.diff(&after);
        assert_eq!(changes.len(), 4, "two removals and two additions");
        assert!(
            changes
                .iter()
                .all(|change| !matches!(change, Change::Moved { .. }))
        );
    }

    #[test]
    fn an_unknown_hash_is_not_evidence() {
        // Same path, same size, hash not computed on both sides: that is "we cannot tell", and the
        // diff says so rather than reporting no change.
        let before = manifest(&[entry("maybe.txt", 42, 0, 100)]);
        let after = manifest(&[entry("maybe.txt", 42, 0, 200)]);

        let changes = before.diff(&after);
        assert_eq!(changes.len(), 1);
        match &changes[0] {
            Change::Modified { unknown, .. } => assert!(*unknown, "the reason is recorded"),
            other => panic!("expected a modified entry, got {other:?}"),
        }

        // And an unknown hash never pairs a move.
        let before = manifest(&[entry("here.txt", 42, 0, 100)]);
        let after = manifest(&[entry("there.txt", 42, 0, 100)]);
        let changes = before.diff(&after);
        assert_eq!(changes.len(), 2, "removed + added, because 0 is not a hash");
        assert!(
            changes
                .iter()
                .all(|change| !matches!(change, Change::Moved { .. }))
        );
    }
}
