#!/usr/bin/env python3
"""Validate the two implementation-first ladders.

Checks:
  1. schema and numbering: contiguous 001..N, unique slugs, bounded values;
  2. directories: one per row, no missing or orphan numbered directory;
  3. artefact contract: C++ main.cpp + add_test; Rust Cargo.toml + src + tests;
  4. generated READMEs and track READMEs are in sync with ladder.toml;
  5. markdown links resolve;
  6. no TODO/FIXME and every Rust unsafe has a // SAFETY: note.

Usage:
    python3 catalog/verify.py
    python3 catalog/verify.py --quiet
"""

from __future__ import annotations

import argparse
import re
import sys
from urllib.parse import unquote

import render as r

ROOT = r.ROOT
NUM_RE = re.compile(r"^(\d{3}) --- (.+)$")
SLUG_RE = re.compile(r"^[a-z0-9]+(_[a-z0-9]+)*$")
REQUIRED = ("num", "slug", "title", "difficulty", "minutes", "topics", "modes", "prereqs", "summary")
TEST_RE = re.compile(r"#\[\s*(?:[A-Za-z_][A-Za-z0-9_]*::)?test\b")
UNSAFE_RE = re.compile(r"\bunsafe\s*(?:\{|fn\b|impl\b|trait\b|extern\b)")
SAFETY_RE = re.compile(r"// SAFETY:|# Safety")
SKIP_PARTS = {"target", "build", "build-asan", ".git", ".cache", "reference"}
PROBLEMS: list[str] = []


def fail(message: str) -> None:
    PROBLEMS.append(message)


def source_text(directory: Path) -> str:
    chunks = []
    for path in sorted(directory.rglob("*")):
        if not path.is_file() or path.suffix not in {".rs", ".cpp", ".hpp", ".h", ".cc", ".cxx"}:
            continue
        if SKIP_PARTS & set(path.relative_to(directory).parts):
            continue
        chunks.append(path.read_text(encoding="utf-8", errors="replace"))
    return "\n".join(chunks)


def check_row(meta: dict, lang: str, row: dict, seen: set[str], previous: int) -> None:
    where = f"{lang} {row.get('num', '?')}"
    missing = [key for key in REQUIRED if key not in row]
    if missing:
        fail(f"{where}: missing {', '.join(missing)}")
        return
    num = row["num"]
    if not re.fullmatch(r"\d{3}", num):
        fail(f"{where}: num must be three digits")
    elif int(num) != previous + 1:
        fail(f"{where}: expected number {previous + 1:03d}")
    if not SLUG_RE.fullmatch(row["slug"]):
        fail(f"{where}: invalid slug {row['slug']!r}")
    if row["slug"] in seen:
        fail(f"{where}: duplicate slug {row['slug']}")
    seen.add(row["slug"])
    if not 1 <= row["difficulty"] <= 5:
        fail(f"{where}: difficulty outside 1..5")
    cap = 240 if row.get("capstone") else 120
    if not 1 <= row["minutes"] <= cap:
        fail(f"{where}: minutes outside 1..{cap}")
    if not row["topics"] or not all(isinstance(topic, str) and topic for topic in row["topics"]):
        fail(f"{where}: topics must be a non-empty string list")
    if "implement" not in row["modes"] or "tests" not in row["modes"]:
        fail(f"{where}: modes must include implement and tests")
    for prereq in row["prereqs"]:
        if not re.fullmatch(r"\d{3}", prereq) or int(prereq) >= int(num):
            fail(f"{where}: invalid prerequisite {prereq!r}")
    if not row["summary"].strip():
        fail(f"{where}: empty summary")
    if not r.item_dir(meta, lang, row).is_dir():
        fail(f"{where}: missing directory {r.item_dir(meta, lang, row).name}")


def check_cpp(directory: Path, where: str) -> None:
    if not (directory / "main.cpp").is_file():
        fail(f"{where}: missing main.cpp")
    cmake = directory / "CMakeLists.txt"
    if not cmake.is_file():
        fail(f"{where}: missing CMakeLists.txt")
        return
    text = cmake.read_text(encoding="utf-8", errors="replace")
    if not any(token in text for token in ("add_test", "gtest_discover_tests", "ladder_add_gtest_test")):
        fail(f"{where}: CMakeLists.txt registers no test (add_test/gtest_discover_tests)")


def check_rust(directory: Path, where: str) -> None:
    manifests = [
        path for path in directory.rglob("Cargo.toml")
        if not SKIP_PARTS & set(path.relative_to(directory).parts)
    ]
    if not manifests:
        fail(f"{where}: no Cargo.toml")
        return
    if not any((path.parent / "src").is_dir() for path in manifests):
        fail(f"{where}: no src/ beside a Cargo.toml")
    text = source_text(directory)
    if not TEST_RE.search(text):
        fail(f"{where}: no #[test] anywhere")
    lines = text.splitlines()
    for index, line in enumerate(lines):
        if line.lstrip().startswith(("//", "*", "/*")):
            continue
        if UNSAFE_RE.search(line):
            if not any(SAFETY_RE.search(previous) for previous in lines[max(0, index - 5): index + 1]):
                fail(f"{where}: unsafe without // SAFETY: note")
                break


def check_dirs(meta: dict, lang: str, rows: list[dict]) -> None:
    root = ROOT / meta[f"{lang}_root"]
    expected = {f"{row['num']} --- {row['slug']}" for row in rows}
    actual = {
        path.name for path in root.iterdir()
        if path.is_dir() and NUM_RE.fullmatch(path.name)
    }
    for name in sorted(expected - actual):
        fail(f"{lang}: missing numbered directory {name}")
    for name in sorted(actual - expected):
        fail(f"{lang}: orphan numbered directory {name}")
    for row in rows:
        directory = r.item_dir(meta, lang, row)
        if not directory.is_dir():
            continue
        where = f"{lang} {row['num']} ({directory.name})"
        if lang == "cpp":
            check_cpp(directory, where)
        else:
            check_rust(directory, where)
        text = source_text(directory)
        if "TODO" in text or "FIXME" in text:
            fail(f"{where}: TODO/FIXME left in source")


def check_extended(meta: dict, lang: str) -> None:
    root = ROOT / meta[f"{lang}_root"] / "extended"
    if not root.is_dir():
        return
    for directory in sorted(root.iterdir()):
        if not directory.is_dir() or not NUM_RE.fullmatch(directory.name):
            continue
        where = f"{lang} extended {directory.name}"
        readme = directory / "README.md"
        if not readme.is_file():
            fail(f"{where}: missing README.md")
        else:
            text = readme.read_text(encoding="utf-8", errors="replace")
            for heading in ("## Problem", "## Examples", "## Interface", "## Run"):
                if heading not in text:
                    fail(f"{where}: README lacks {heading}")
        if lang == "cpp":
            check_cpp(directory, where)
        else:
            check_rust(directory, where)


def check_docs(doc: dict) -> None:
    for lang in r.LANGS:
        for path, expected in r.outputs(doc, lang):
            current = path.read_text(encoding="utf-8") if path.exists() else None
            if current != expected:
                fail(f"{path.relative_to(ROOT)}: stale (run `python3 catalog/render.py`)")


def _prose(text: str) -> str:
    text = re.sub(r"```.*?```", "", text, flags=re.S)
    return re.sub(r"`[^`]*`", "", text)


def check_links() -> int:
    count = 0
    for doc in sorted(ROOT.rglob("*.md")):
        if SKIP_PARTS & set(doc.relative_to(ROOT).parts):
            continue
        count += 1
        text = _prose(doc.read_text(encoding="utf-8", errors="replace"))
        for raw in re.findall(r"\]\((<[^>]+>|[^)#\s]+)", text):
            target = raw[1:-1] if raw.startswith("<") else raw
            target = unquote(target)
            if target.startswith(("http://", "https://", "mailto:", "#", "/")):
                continue
            if not (doc.parent / target).exists():
                fail(f"{doc.relative_to(ROOT)}: broken link -> {target}")
    return count


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args(argv)

    doc = r.load()
    meta = doc["meta"]
    if meta.get("schema") != 2:
        fail("meta.schema must be 2")
    for lang in r.LANGS:
        rows = doc.get(lang, [])
        seen: set[str] = set()
        for index, row in enumerate(rows, 1):
            check_row(meta, lang, row, seen, index - 1)
        check_dirs(meta, lang, rows)
        check_extended(meta, lang)
    check_docs(doc)
    links = check_links()

    for leftover in ("rust/practices/000 --- INDEX.md", "cpp/practices/000 --- INDEX.md"):
        if (ROOT / leftover).exists():
            fail(f"{leftover}: obsolete generated index")

    if PROBLEMS:
        print(f"{len(PROBLEMS)} problem(s):", file=sys.stderr)
        for problem in PROBLEMS:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    if not args.quiet:
        for lang in r.LANGS:
            rows = doc[lang]
            print(f"  {lang:<4} {len(rows):>3} items | {sum(row['minutes'] for row in rows):>3} min")
        print(f"  links: {links} markdown file(s) checked")
        print("OK: schema, directories, artefacts, READMEs and links agree.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
