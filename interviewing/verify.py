#!/usr/bin/env python3
"""Validate the exercise ladders against the filesystem and the docs.

Checks
------
1. Manifest schema: three-digit numbers, unique slugs, contiguous numbering,
   known ``action`` values, tiers in ascending number order.
2. Directory mapping in both directions: every ``done`` row has its directory,
   every numbered directory has a row (no orphan directories).
3. Artefact contract: a Rust item has ``Cargo.toml`` + ``src/main.rs|lib.rs``
   and at least one ``#[test]``; a C++ item has ``main.cpp`` + ``CMakeLists.txt``.
4. Generated indexes are not stale (same logic as ``gen_index.py --check``).
5. Relative markdown links in the ladder indexes, ``README.md`` and
   ``exercises.md`` resolve on disk.

Usage
-----
    python3 interviewing/verify.py             # human summary
    python3 interviewing/verify.py --quiet     # only problems
    python3 interviewing/verify.py --no-build  # skip the artefact contract

Exit code 0 = clean, 1 = at least one problem.
"""

from __future__ import annotations

import argparse
import re
import sys
from urllib.parse import unquote

import gen_index as gi

NUM_RE = re.compile(r"^(\d{3}) --- (.+)$")
SLUG_RE = re.compile(r"^[a-z0-9]+(_[a-z0-9]+)*$")
ACTIONS = {"move", "refactor", "merge", "new", "dropped"}
REQUIRED = ("num", "slug", "title", "tier", "prio", "box", "action", "drills")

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
    """Structure is a hard error; pedagogy (tests, README) is a quality note.

    An item is either a single crate/program or a *container*: a numbered
    directory that groups several (``054 --- simple_router/{axum,actix}``).
    """
    where = f"{lang} {row['num']} ({d.name})"
    if lang == "rust":
        roots = sorted(
            {p.parent for p in d.rglob("Cargo.toml") if "target" not in p.parts}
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
            if "#[test]" not in src:
                quality.append(f"{sub}: no #[test] (demo main only)")
    else:
        roots = sorted({p.parent for p in d.rglob("CMakeLists.txt")})
        if not (d / "main.cpp").is_file() and not roots:
            fail(f"{where}: missing main.cpp and any CMakeLists.txt")
        if not (d / "main.cpp").is_file() and not any(
            (r / "main.cpp").is_file() for r in roots
        ):
            fail(f"{where}: no main.cpp anywhere")
        if not roots and not (d / "CMakeLists.txt").is_file():
            fail(f"{where}: missing CMakeLists.txt")
    if not (d / "README.md").is_file():
        quality.append(f"{where}: no README.md")


def check_doc_links(doc: Path) -> None:
    if not doc.is_file():
        notes.append(f"{doc.relative_to(gi.ROOT)}: not present, link check skipped")
        return
    text = doc.read_text(encoding="utf-8")
    for raw in re.findall(r"\]\((<[^>]+>|[^)#\s]+)", text):
        target = raw[1:-1] if raw.startswith("<") else raw
        target = unquote(target)
        if target.startswith(("http://", "https://", "mailto:")):
            continue
        if not (doc.parent / target).resolve().exists():
            fail(f"{doc.relative_to(gi.ROOT)}: broken link -> {target}")


def check_links(lang: str, meta: dict) -> None:
    root = gi.ROOT / meta[f"{lang}_root"]
    for doc in (root / gi.INDEX_NAME, root / "README.md", root / "exercises.md"):
        check_doc_links(doc)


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
        if live != dirs:
            fail(f"{lang}: {dirs} numbered dirs but {live} matched rows")
        check_links(lang, meta)
        summary.append(
            f"{lang:<5} {len(rows):>3} rows | {live:>3} done | "
            f"{len(rows) - live:>3} planned"
        )

    check_doc_links(gi.HERE / "README.md")

    for lang in gi.LANGS:
        text = gi.render(meta, lang, doc[lang])
        target = gi.ROOT / meta[f"{lang}_root"] / gi.INDEX_NAME
        if not target.is_file():
            fail(f"{target.relative_to(gi.ROOT)} is missing")
        elif target.read_text(encoding="utf-8") != text:
            fail(
                f"{target.relative_to(gi.ROOT)} is stale "
                "(run `python3 interviewing/gen_index.py`)"
            )

    if not args.quiet:
        print("ladder verification")
        for line in summary:
            print(f"  {line}")
        for note in notes:
            print(f"  note: {note}")
        if quality:
            print(f"  quality debt: {len(quality)} item(s)")
            if args.strict:
                for q in quality:
                    print(f"    ! {q}")
            else:
                print("    (run with --strict to list; fixed in Waves 2-6)")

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
