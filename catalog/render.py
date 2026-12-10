#!/usr/bin/env python3
"""Render the track READMEs and every item README from catalog/ladder.toml.

The manifest is the single source of truth.  Item READMEs are deliberately
short: problem, examples, interface, run.  The code and its tests carry the
detail.

Usage:
    python3 catalog/render.py            # write READMEs
    python3 catalog/render.py --check    # fail if any generated README is stale
    python3 catalog/render.py --lang rust --stdout
"""

from __future__ import annotations

import argparse
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
LADDER = HERE / "ladder.toml"
LANGS = ("rust", "cpp")
LANG_TITLE = {"rust": "Rust", "cpp": "C++"}
LEVEL = {1: "starter", 2: "core", 3: "intermediate", 4: "advanced", 5: "expert"}


def load() -> dict:
    with LADDER.open("rb") as fh:
        return tomllib.load(fh)


def item_dir(meta: dict, lang: str, row: dict) -> Path:
    return ROOT / meta[f"{lang}_root"] / f"{row['num']} --- {row['slug']}"


def rust_binary(row: dict) -> bool:
    """True when the Rust item is a runnable binary rather than a library."""
    directory = ROOT / "rust" / "practices" / f"{row['num']} --- {row['slug']}"
    return (directory / "src" / "main.rs").is_file()


def run_block(lang: str, row: dict) -> str:
    name = f"{row['num']} --- {row['slug']}"
    if lang == "cpp":
        migrated = (ROOT / "cpp" / "practices" / f"{row['num']} --- {row['slug']}" / "tests.cpp").is_file()
        if migrated:
            return (
                "```sh\n"
                "cd cpp/practices\n"
                "cmake -S . -B build\n"
                "cmake --build build -j\n"
                f"ctest --test-dir build -R '^{row['slug']}' --output-on-failure\n"
                "```"
            )
        return (
            "```sh\n"
            "cd cpp/practices\n"
            "cmake -S . -B build\n"
            f"cmake --build build --target {row['slug']}\n"
            f"ctest --test-dir build -R '^{row['slug']}$' --output-on-failure\n"
            "```"
        )
    commands = [
        f'cd "rust/practices/{name}"',
        "cargo test --offline",
    ]
    if rust_binary(row):
        commands.append("cargo run --offline")
    return "```sh\n" + "\n".join(commands) + "\n```"


def item_readme(lang: str, row: dict) -> str:
    topics = ", ".join(f"`{topic}`" for topic in row["topics"])
    if lang == "cpp":
        migrated = (ROOT / "cpp" / "practices" / f"{row['num']} --- {row['slug']}" / "tests.cpp").is_file()
        if migrated:
            examples = (
                "`ctest` runs the GoogleTest suite; `-R` selects this item's cases. "
                "Build and run the `_demo` target for a short demonstration."
            )
            interface = (
                "Declarations live in `<slug>.hpp` under `namespace ladder`; the "
                "GoogleTest cases in `tests.cpp` are the specification, and "
                "`main.cpp` is a small demo."
            )
        else:
            examples = (
                "Run the executable with no arguments for a short demo, or with "
                "`--selftest` for the assertions CTest runs."
            )
            interface = (
                "`main.cpp` is the complete translation unit. Public helpers live in "
                "`namespace ladder`; `--selftest` returns non-zero on failure."
            )
    elif lang == "cpp":
        migrated = (ROOT / "cpp" / "practices" / f"{row['num']} --- {row['slug']}" / "tests.cpp").is_file()
        if migrated:
            examples = (
                "`ctest` runs the GoogleTest suite; `-R` selects this item's cases. "
                "Build and run the `_demo` target for a short demonstration."
            )
            interface = (
                "Declarations live in `<slug>.hpp` under `namespace ladder`; the "
                "GoogleTest cases in `tests.cpp` are the specification, and "
                "`main.cpp` is a small demo."
            )
        else:
            examples = (
                "Run the executable with no arguments for a short demo, or with "
                "`--selftest` for the assertions CTest runs."
            )
            interface = (
                "`main.cpp` is the complete translation unit. Public helpers live in "
                "`namespace ladder`; `--selftest` returns non-zero on failure."
            )
    else:
        binary = rust_binary(row)
        if binary:
            examples = (
                "`cargo test` runs the assertions embedded in `src/main.rs`; "
                "`cargo run` starts the service on `127.0.0.1:3000` (set "
                "`JWT_SECRET` to override the development signing key)."
            )
            interface = (
                "`src/main.rs` is the complete program: the `Repository` trait, "
                "the SQLite backend, the JWT helpers, the Axum router and "
                "handlers, and an inline `#[cfg(test)] mod tests` that drives "
                "the router through `tower`'s `oneshot`."
            )
        else:
            examples = (
                "`cargo test` runs the examples encoded as assertions. Use "
                "`cargo test -- --nocapture` when a test prints something useful."
            )
            interface = (
                "The public API is in `src/lib.rs`; the tests ship as an inline "
                "`#[cfg(test)] mod tests` beside it (capstone and workspace items "
                "also carry integration tests under `tests/`)."
            )
    capstone = " · **Capstone**" if row.get("capstone") else ""
    return f"""<!-- generated by catalog/render.py from catalog/ladder.toml -->
# {row['num']} — {row['title']}

**Level:** {row['difficulty']}/5 ({LEVEL[row['difficulty']]}) · \
**Time:** {row['minutes']} min · **Topics:** {topics}{capstone}

## Problem

{row['summary']}

## Examples

{examples}

## Interface

{interface}

## Run

{run_block(lang, row)}
"""


def track_readme(lang: str, meta: dict, rows: list[dict]) -> str:
    title = LANG_TITLE[lang]
    lines = [
        "<!-- generated by catalog/render.py from catalog/ladder.toml -->",
        f"# {title} exercise ladder",
        "",
        f"{len(rows)} implementation-first exercises, ordered by difficulty. Each one is",
        "a small program or crate with a reference implementation, executable tests and",
        "a short problem prompt. Nothing here is a reading assignment: open the item,",
        "implement the contract, run the tests, then read the code.",
        "",
    ]
    if any(row.get("capstone") for row in rows):
        lines += [
            "> **Capstones.** The last items integrate many earlier ideas and are",
            "> budgeted well beyond a normal session — treat them as small projects.",
            "",
        ]
    lines += [
        "## How to work",
        "",
        "1. Start at `001` and move down. If an item is too easy, prove it by passing",
        "   the tests in one sitting and move on.",
        "2. Read only `## Problem` before coding. The tests are the specification.",
        "3. Keep a session to the stated time. If it overruns, stop and write down the",
        "   missing invariant rather than pushing through.",
        "4. Use `extended/` only after the main ladder; those items are over 60 minutes.",
        "5. Platform-specific material lives in `labs/` and is deliberately not numbered.",
        "",
        "## Ladder",
        "",
        "| # | Exercise | Level | Time | Topics |",
        "|---|----------|-------|------|--------|",
    ]
    for row in rows:
        link = f"[{row['title']}](<practices/{row['num']} --- {row['slug']}>)"
        topics = ", ".join(row["topics"])
        lines.append(
            f"| {row['num']} | {link} | {LEVEL[row['difficulty']]} | "
            f"{row['minutes']} min | {topics} |"
        )
    lines += [
        "",
        "## Verify",
        "",
        "```sh",
        "python3 catalog/render.py --check",
        "python3 catalog/verify.py",
    ]
    if lang == "rust":
        lines += ["./rust/practices/verify.sh", "```"]
    else:
        lines += [
            "cmake -S cpp/practices -B cpp/practices/build",
            "cmake --build cpp/practices/build -j",
            "ctest --test-dir cpp/practices/build --output-on-failure",
            "```",
        ]
    lines.append("")
    return "\n".join(lines)


def outputs(doc: dict, lang: str) -> list[tuple[Path, str]]:
    meta = doc["meta"]
    rows = doc[lang]
    result: list[tuple[Path, str]] = [
        (ROOT / lang / "README.md", track_readme(lang, meta, rows))
    ]
    for row in rows:
        result.append((item_dir(meta, lang, row) / "README.md", item_readme(lang, row)))
    return result


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true", help="fail if a generated README is stale")
    ap.add_argument("--lang", choices=LANGS, help="restrict to one ladder")
    ap.add_argument("--stdout", action="store_true", help="print instead of writing")
    args = ap.parse_args(argv)

    doc = load()
    stale = 0
    for lang in (args.lang,) if args.lang else LANGS:
        for path, text in outputs(doc, lang):
            if args.stdout:
                print(text)
                continue
            current = path.read_text(encoding="utf-8") if path.exists() else None
            if current == text:
                continue
            if args.check:
                print(f"STALE   {path.relative_to(ROOT)}")
                stale += 1
            else:
                path.write_text(text, encoding="utf-8")
                print(f"wrote   {path.relative_to(ROOT)}")

    if stale:
        print(f"\n{stale} stale file(s); run `python3 catalog/render.py`.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
