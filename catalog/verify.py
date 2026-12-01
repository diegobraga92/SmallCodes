#!/usr/bin/env python3
"""Validate the exercise ladders against the filesystem and the docs.

Checks
------
1. Manifest schema: three-digit numbers, unique slugs, contiguous numbering,
   known ``action`` values, tiers in ascending number order.
2. Directory mapping in both directions: every ``done`` row has its directory,
   every numbered directory has a row (no orphan directories).
3. Artefact contract: a Rust item has ``Cargo.toml`` + ``src/main.rs|lib.rs``;
   a C++ item has ``main.cpp`` + ``CMakeLists.txt``.
4. Generated indexes are not stale (same logic as ``gen_index.py --check``).
5. Every relative markdown link in the repo resolves on disk (fenced code blocks
   and inline code are skipped, so ``[x](auto&&)`` in a snippet is not a link).
6. Every ``<lang>/README.md`` agrees with the manifest: each catalogue row links to an
   existing ``NNN --- slug`` directory, the number/slug/priority match the row, the
   Drills column is exactly the row's ``drills`` list, and the ladder is covered once.
7. Drill anchors resolve. ``README.md#w06--stack-heap-box-rcrefcell`` in an item README
   must be a heading in the merged track README, and no document may still name a
   retired per-language file (``exercises.md``, ``theory_drills.md``, …).
8. Study contract, reported as *quality debt*: a ``README.md`` that answers the
   four questions below, at least one registered test, no leftover ``TODO`` /
   ``FIXME``, and a ``// SAFETY:`` note on every ``unsafe``.  ``--strict`` makes
   that debt fatal -- it is the release gate once the retrofit wave lands.

An item README is expected to carry these sections:

    ## Problem          what is asked, and the input/output shape
    ## Why this design  the tradeoffs chosen, and the alternatives rejected
    ## Complexity       time/space per operation, and what it costs
    ## What breaks      edge cases that a naive implementation gets wrong

Usage
-----
    python3 catalog/verify.py             # human summary
    python3 catalog/verify.py --quiet     # only problems
    python3 catalog/verify.py --no-build  # skip the artefact contract
    python3 catalog/verify.py --strict    # treat quality debt as failure
    python3 catalog/verify.py --audit     # comment/why density per item

Exit code 0 = clean, 1 = at least one problem.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path
from urllib.parse import unquote

import gen_index as gi

NUM_RE = re.compile(r"^(\d{3}) --- (.+)$")
SLUG_RE = re.compile(r"^[a-z0-9]+(_[a-z0-9]+)*$")
ACTIONS = {"move", "refactor", "merge", "new", "dropped"}
REQUIRED = ("num", "slug", "title", "tier", "prio", "box", "action", "drills")

#: Sections every item README must contain (the study contract).
README_SECTIONS = ("## Problem", "## Why this design", "## Complexity", "## What breaks")

#: Either a `// SAFETY:` note on the block or a `/// # Safety` doc section on the
#: function; both are the documented convention, so both count.
SAFETY_RE = re.compile(r"// SAFETY:|# Safety")

#: Real unsafe syntax only -- `unsafe {`, `unsafe fn`, `unsafe impl`, `unsafe trait`,
#: `unsafe extern`. The bare word also occurs in prose, which is why the check
#: skips comment lines.
UNSAFE_RE = re.compile(r"\bunsafe\s*(?:\{|fn\b|impl\b|trait\b|extern\b)")

SOURCE_SUFFIXES = {".rs", ".cpp", ".cc", ".cxx", ".hpp", ".hh", ".h"}
BUILD_PARTS = {"target", "build"}

#: A registered test. `#[test]` is the plain case; `#[tokio::test]` and
#: `#[actix_web::test]` are just as much tests, and missing them made the debt
#: report claim three tested items were untested.
TEST_RE = re.compile(r"#\[\s*(?:[A-Za-z_][A-Za-z0-9_]*::)?test\b")

#: Item subdirectories that hold context material -- the other side of an FFI
#: boundary, an earlier prototype the item supersedes -- rather than the
#: artefact itself. Never compiled by the item, so never part of its contract,
#: its test count or its audit numbers.
NON_ARTEFACT = {"reference"}

MD_SKIP = {".git", "target", "node_modules", "__pycache__", "build"}
FENCE_RE = re.compile(r"^[ \t]*(?:```|~~~).*?^[ \t]*(?:```|~~~)", re.S | re.M)
INLINE_CODE_RE = re.compile(r"`[^`\n]*`")

problems: list[str] = []
notes: list[str] = []
quality: list[str] = []


def fail(msg: str) -> None:
    problems.append(msg)


def check_row(meta: dict, lang: str, row: dict, seen: dict[str, str]) -> None:
    where = f"{lang} {row.get('num', '???')}"
    for key in REQUIRED:
        if key not in row:
            fail(f"{where}: missing required key `{key}`")
    if not re.fullmatch(r"\d{3}", str(row.get("num", ""))):
        fail(f"{where}: num must be three digits")
    if not SLUG_RE.fullmatch(str(row.get("slug", ""))):
        fail(f"{where}: slug `{row.get('slug')}` is not snake_case")
    if row.get("action") not in ACTIONS:
        fail(f"{where}: unknown action `{row.get('action')}`")
    if row.get("prio") not in {"P0", "P1", "P2", "P3"}:
        fail(f"{where}: unknown priority `{row.get('prio')}`")
    slug = row.get("slug", "")
    if slug in seen:
        fail(f"{where}: duplicate slug `{slug}` (also {seen[slug]})")
    else:
        seen[slug] = where
    for drill in row.get("drills", []):
        if not re.fullmatch(r"[WSDXP]\d{2}", drill):
            fail(f"{where}: malformed drill id `{drill}`")


def check_numbering(meta: dict, lang: str, rows: list[dict]) -> None:
    nums = [r["num"] for r in rows]
    expected = [f"{i:03d}" for i in range(1, len(rows) + 1)]
    if nums != expected:
        missing = sorted(set(expected) - set(nums))
        extra = sorted(set(nums) - set(expected))
        fail(
            f"{lang}: numbering is not 001..{len(rows):03d} "
            f"(missing={missing or '-'}, unexpected={extra or '-'})"
        )
    seen_tier: dict[str, int] = {}
    for row in rows:
        last = seen_tier.get(row["tier"])
        if last is not None and int(row["num"]) < last:
            fail(f"{lang} {row['num']}: tier `{row['tier']}` is out of order")
        seen_tier[row["tier"]] = int(row["num"])
    tiers = list(seen_tier)
    firsts = [int(next(r["num"] for r in rows if r["tier"] == t)) for t in tiers]
    if firsts != sorted(firsts):
        fail(f"{lang}: tier blocks are not in ascending order: {tiers}")


def check_dirs(meta: dict, lang: str, rows: list[dict]) -> tuple[int, int]:
    root = gi.ROOT / meta[f"{lang}_root"]
    done = sorted(
        p.name for p in root.iterdir() if p.is_dir() and NUM_RE.match(p.name)
    )
    known = {f"{r['num']} --- {r['slug']}" for r in rows}
    for name in done:
        m = NUM_RE.match(name)
        if name not in known:
            fail(f"{lang}: orphan directory `{name}` has no ladder row")
        elif m and m.group(2) != next(
            r["slug"] for r in rows if r["num"] == m.group(1)
        ):
            fail(f"{lang}: directory `{name}` slug does not match the manifest")
    live = 0
    for row in rows:
        d = gi.item_dir(meta, lang, row)
        if not d.is_dir():
            continue
        live += 1
        check_artefact(lang, row, d)
    return live, len(done)


def check_artefact(lang: str, row: dict, d) -> None:
    """Structure is a hard error; missing tests are a quality note.

    An item is either a single crate/program or a *container*: a numbered
    directory that groups several (``054 --- simple_router/{axum,actix}``).
    README content is checked by ``check_study_contract``.
    """
    where = f"{lang} {row['num']} ({d.name})"
    if lang == "rust":
        roots = sorted(
            {
                p.parent
                for p in d.rglob("Cargo.toml")
                if "target" not in p.parts
                and not NON_ARTEFACT & set(p.relative_to(d).parts)
            }
        )
        if not roots:
            fail(f"{where}: no Cargo.toml (not even nested)")
        for root in roots:
            sub = f"{where}/{root.relative_to(d)}" if root != d else where
            if not any((root / "src" / f).is_file() for f in ("main.rs", "lib.rs")):
                fail(f"{sub}: missing src/main.rs or src/lib.rs")
            src = "".join(
                p.read_text(encoding="utf-8", errors="replace")
                for p in root.rglob("*.rs")
                if "target" not in p.parts
            )
            if not TEST_RE.search(src):
                quality.append(f"{sub}: no #[test] (demo main only)")
    else:
        roots = sorted(
            {
                p.parent
                for p in d.rglob("CMakeLists.txt")
                if not NON_ARTEFACT & set(p.relative_to(d).parts)
            }
        )
        if not (d / "main.cpp").is_file() and not roots:
            fail(f"{where}: missing main.cpp and any CMakeLists.txt")
        if not (d / "main.cpp").is_file() and not any(
            (r / "main.cpp").is_file() for r in roots
        ):
            fail(f"{where}: no main.cpp anywhere")
        if not roots and not (d / "CMakeLists.txt").is_file():
            fail(f"{where}: missing CMakeLists.txt")


def source_text(d: Path) -> str:
    """Every hand-written source file under an item, build output excluded."""
    return "".join(
        p.read_text(encoding="utf-8", errors="replace")
        for p in sorted(d.rglob("*"))
        if p.suffix in SOURCE_SUFFIXES
        and not BUILD_PARTS & set(p.parts)
        and not NON_ARTEFACT & set(p.relative_to(d).parts)
    )


def check_study_contract(lang: str, row: dict, d: Path) -> None:
    """The 'what and why' bar: measured, reported, fatal only under ``--strict``."""
    where = f"{lang} {row['num']} ({d.name})"
    if not (d / "README.md").is_file():
        quality.append(f"{where}: no README.md")
    else:
        text = (d / "README.md").read_text(encoding="utf-8", errors="replace")
        missing = [h for h in README_SECTIONS if h not in text]
        if missing:
            quality.append(f"{where}: README.md lacks {', '.join(missing)}")
    src = source_text(d)
    if "TODO" in src or "FIXME" in src:
        quality.append(f"{where}: TODO/FIXME left in the source")
    # The convention is "a comment directly above the block", so measure lines,
    # not bytes: five lines of headroom covers a `///` doc comment plus the
    # `// SAFETY:` paragraph it belongs to.
    lines = src.splitlines()
    for i, line in enumerate(lines):
        # Only real code counts: `unsafe impl` appears in prose in these files,
        # and a comment explaining safety is not a block that needs one.
        if line.lstrip().startswith(("//", "*", "/*")):
            continue
        if not UNSAFE_RE.search(line):
            continue
        if not any(SAFETY_RE.search(prev) for prev in lines[max(0, i - 5): i + 1]):
            quality.append(f"{where}: `unsafe` without a // SAFETY: note")
            break
    if lang == "cpp":
        cmake = "".join(
            p.read_text(encoding="utf-8", errors="replace")
            for p in sorted(d.rglob("CMakeLists.txt"))
            if not NON_ARTEFACT & set(p.relative_to(d).parts)
        )
        if "add_test" not in cmake:
            quality.append(f"{where}: no add_test() in CMakeLists.txt")


def _prose(text: str) -> str:
    """Drop fenced blocks and inline code: a link there is an example, not a link."""
    return INLINE_CODE_RE.sub("", FENCE_RE.sub("", text))


def check_doc_links(doc: Path) -> None:
    if not doc.is_file():
        fail(f"{doc.relative_to(gi.ROOT)}: missing")
        return
    text = doc.read_text(encoding="utf-8")
    for raw in re.findall(r"\]\((<[^>]+>|[^)#\s]+)", _prose(text)):
        target = raw[1:-1] if raw.startswith("<") else raw
        target = unquote(target)
        if target.startswith(("http://", "https://", "mailto:", "#", "/")):
            continue
        if not (doc.parent / target).exists():
            fail(f"{doc.relative_to(gi.ROOT)}: broken link -> {target}")


def check_all_doc_links() -> int:
    """Check every markdown file in the repo, not just the three per ladder."""
    count = 0
    for doc in sorted(gi.ROOT.rglob("*.md")):
        if MD_SKIP & set(doc.relative_to(gi.ROOT).parts):
            continue
        check_doc_links(doc)
        count += 1
    return count


# -- the track README is the written track: check it against the manifest ----

#: The five documents that used to sit beside each track's README. The merge folded
#: them into `<lang>/README.md`; a reference to one of these is now a dangling path
#: that no link check can see, because the name only appears in prose or inline code.
RETIRED = ("exercises.md", "theory_drills.md", "practice_plan.md",
           "readiness_scorecard.md", "REFS.md")

CATALOGUE_ROW = re.compile(
    r"^\| \[(\d{3})\]\(<practices/(\d{3}) --- ([a-z0-9_]+)>\) \| (\w\w) \|")


def heading_anchor(text: str) -> str:
    """GitHub's anchor for a heading: lower-case, punctuation dropped, spaces -> '-'."""
    t = text.strip().lower().replace("`", "")
    t = re.sub(r"[^\w\- ]", "", t, flags=re.UNICODE)
    return t.replace(" ", "-")


def readme_anchors(text: str) -> dict[str, str]:
    """Anchor -> heading text, for every `##`/`###`/`####` heading in a README."""
    out: dict[str, str] = {}
    fence = False
    for line in text.split("\n"):
        if line.lstrip().startswith(("```", "~~~")):
            fence = not fence
            continue
        if fence:
            continue
        m = re.match(r"^#{2,6} (.+)$", line)
        if m:
            out[heading_anchor(m.group(1))] = m.group(1)
    return out


def check_track_readme(lang: str, meta: dict, rows: list[dict]) -> None:
    """The README must agree with the manifest, row for row, and its anchors resolve.

    This is the check whose absence let the old catalogue claim ``41 items`` beside a
    ``43 of 43`` status line, and let 32 rows show "no crate" for a crate that existed.
    """
    path = gi.ROOT / lang / "README.md"
    if not path.is_file():
        fail(f"{lang}: README.md is missing")
        return
    text = path.read_text(encoding="utf-8")
    anchors = readme_anchors(text)

    seen: dict[str, str] = {}
    for line in text.split("\n"):
        m = CATALOGUE_ROW.match(line)
        if not m:
            continue
        num, dirnum, slug = m.group(1), m.group(2), m.group(3)
        if num != dirnum:
            fail(f"{lang} README: row {num} links to directory {dirnum}")
            continue
        if num in seen:
            fail(f"{lang} README: row {num} appears twice")
        seen[num] = slug
        row = next((r for r in rows if r["num"] == num), None)
        if row is None:
            fail(f"{lang} README: row {num} has no ladder row")
            continue
        if slug != row["slug"]:
            fail(f"{lang} README: row {num} links to `{slug}`, manifest says `{row['slug']}`")
        if not gi.item_dir(meta, lang, row).is_dir():
            fail(f"{lang} README: row {num} links to a directory that does not exist")
        if m.group(4) != row["prio"]:
            fail(f"{lang} README: row {num} says {m.group(4)}, manifest says {row['prio']}")
        drills = set(re.findall(r"\[([WSDXP]\d{2})\]\(#", line))
        if drills != set(row["drills"]):
            fail(
                f"{lang} README: row {num} drills {sorted(drills)} != manifest "
                f"{sorted(row['drills'])}"
            )
    missing = sorted({r["num"] for r in rows} - set(seen))
    if missing:
        fail(f"{lang} README: catalogue is missing rows {missing}")

    # every drill id in the manifest must be a heading, exactly once
    for row in rows:
        for drill in row["drills"]:
            heads = [a for a, h in anchors.items() if h.split(" ")[0].startswith(drill)]
            if not heads:
                fail(f"{lang} README: drill `{drill}` has no heading")

    # every in-README anchor must resolve to a heading
    for anchor_id in re.findall(r"\]\(#([\w-]+)\)", text):
        if anchor_id not in anchors:
            fail(f"{lang} README: anchor `#{anchor_id}` has no heading")


def check_repo_references() -> None:
    """Cross-file drill/anchor links resolve, and no retired filename survives."""
    readmes = {
        lang: gi.ROOT / lang / "README.md" for lang in gi.LANGS
    }
    cache = {lang: readme_anchors(p.read_text(encoding="utf-8"))
             for lang, p in readmes.items() if p.is_file()}
    for doc in sorted(gi.ROOT.rglob("*.md")):
        if MD_SKIP & set(doc.relative_to(gi.ROOT).parts):
            continue
        body = doc.read_text(encoding="utf-8", errors="replace")
        for m in re.finditer(r"\]\(\s*<?([^)\s>]*README\.md)#([\w-]+)", body):
            ref = m.group(1)
            if ref.startswith("http"):
                continue
            lang = (doc.parent / ref).resolve().parent.name
            if lang not in cache:
                continue
            if m.group(2) not in cache[lang]:
                fail(
                    f"{doc.relative_to(gi.ROOT)}: `{ref}#{m.group(2)}` "
                    "does not resolve to a heading"
                )
        for old in RETIRED:
            if re.search(rf"(?<![\w/]){re.escape(old)}", body):
                fail(f"{doc.relative_to(gi.ROOT)}: still refers to retired `{old}`")



def audit(lang: str, meta: dict, rows: list[dict]) -> None:
    """Comment density per live item: makes the study surface visible."""
    print(f"\n{lang} — comment audit (informational, never fatal)")
    print(f"  {'item':38s} {'lines':>6} {'cmt':>5} {'why':>4} {'tests':>5} {'doc':>4} {'readme':>6}")
    for row in rows:
        d = gi.item_dir(meta, lang, row)
        if not d.is_dir():
            continue
        lines = cmt = why = tests = doc = 0
        for p in sorted(d.rglob("*")):
            if p.suffix not in SOURCE_SUFFIXES or BUILD_PARTS & set(p.parts):
                continue
            if NON_ARTEFACT & set(p.relative_to(d).parts):
                continue
            for line in p.read_text(encoding="utf-8", errors="replace").splitlines():
                s = line.strip()
                lines += 1
                if s.startswith(("//", "/*", "*")):
                    cmt += 1
                if s.startswith(("///", "//!")):
                    doc += 1
                if re.search(r"\b(why|because|trade-?off|rationale|invariant)\b", s, re.I):
                    why += 1
                if TEST_RE.search(s):
                    tests += 1
        readme = "yes" if (d / "README.md").is_file() else "-"
        print(
            f"  {d.name:38s} {lines:6d} {cmt:5d} {why:4d} {tests:5d} {doc:4d} {readme:>6}"
        )


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--quiet", action="store_true", help="only print problems")
    ap.add_argument(
        "--no-build",
        action="store_true",
        help="skip the artefact contract (Cargo.toml/main.cpp/#[test] checks)",
    )
    ap.add_argument(
        "--strict",
        action="store_true",
        help="treat missing tests/READMEs as errors (use from Wave 2 onwards)",
    )
    ap.add_argument(
        "--audit",
        action="store_true",
        help="print comment/why density per item (informational)",
    )
    args = ap.parse_args(argv)

    doc = gi.load()
    meta = doc["meta"]
    summary: list[str] = []

    for lang in gi.LANGS:
        rows = doc[lang]
        seen: dict[str, str] = {}
        for row in rows:
            check_row(meta, lang, row, seen)
        check_numbering(meta, lang, rows)
        if args.no_build:
            live = sum(1 for r in rows if gi.item_dir(meta, lang, r).is_dir())
            dirs = live
        else:
            live, dirs = check_dirs(meta, lang, rows)
            for row in rows:
                d = gi.item_dir(meta, lang, row)
                if d.is_dir():
                    check_study_contract(lang, row, d)
        if live != dirs:
            fail(f"{lang}: {dirs} numbered dirs but {live} matched rows")
        check_track_readme(lang, meta, rows)
        summary.append(
            f"{lang:<5} {len(rows):>3} rows | {live:>3} done | "
            f"{len(rows) - live:>3} planned"
        )

    docs = check_all_doc_links()
    check_repo_references()

    for lang in gi.LANGS:
        text = gi.render(meta, lang, doc[lang])
        target = gi.ROOT / meta[f"{lang}_root"] / gi.INDEX_NAME
        if not target.is_file():
            fail(f"{target.relative_to(gi.ROOT)} is missing")
        elif target.read_text(encoding="utf-8") != text:
            fail(
                f"{target.relative_to(gi.ROOT)} is stale "
                "(run `python3 catalog/gen_index.py`)"
            )

    if not args.quiet:
        print("ladder verification")
        for line in summary:
            print(f"  {line}")
        for note in notes:
            print(f"  note: {note}")
        print(f"  links: {docs} markdown file(s) checked")
        if quality:
            print(f"  quality debt: {len(quality)} item(s)")
            if args.strict:
                for q in quality:
                    print(f"    ! {q}")
            else:
                print("    (run with --strict to list; cleared by the retrofit wave)")
    if args.audit:
        for lang in gi.LANGS:
            audit(lang, meta, doc[lang])

    if args.strict:
        problems.extend(quality)

    if problems:
        print(f"\n{len(problems)} problem(s):", file=sys.stderr)
        for p in problems:
            print(f"  - {p}", file=sys.stderr)
        return 1

    if not args.quiet:
        print("\nOK: numbering, directories, artefact contract, links and indexes agree.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
