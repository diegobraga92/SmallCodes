# Ladder tooling

`ladder.toml` is the only hand-written catalogue. Each row is one of:

```toml
[[rust]]
num = "001"
slug = "fizzbuzz"
title = "FizzBuzz"
difficulty = 1
minutes = 15
topics = ["basics", "iteration"]
modes = ["implement", "tests"]
prereqs = []
summary = "Divisibility, match on tuples, no allocation in the hot path."
```

Fields:

| field | meaning |
|-------|---------|
| `num` | three digits, contiguous from `001`, ordered by difficulty |
| `slug` | matches the directory suffix and, for Rust, the crate name |
| `difficulty` | `1` starter … `5` expert |
| `minutes` | `1..60` for the main ladder |
| `topics` | searchable labels |
| `modes` | must include `implement` and `tests` |
| `prereqs` | earlier item numbers |
| `summary` | the paragraph rendered into `## Problem` |

Commands:

```sh
python3 catalog/render.py            # write every README
python3 catalog/render.py --check    # fail if a README is stale
python3 catalog/verify.py            # schema, dirs, artefacts, READMEs, links
```

`extended/` and `labs/` are outside the numbered manifest. `extended/` items
have their own READMEs and tests but exceed the 60-minute promise; `labs/` is
reference material only.
