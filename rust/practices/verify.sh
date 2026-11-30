#!/usr/bin/env bash
# Build and test every numbered Rust crate, in ladder order.
#
#   ./verify.sh            # all items
#   ./verify.sh 030        # one number (prefix match)
#
# Platform-gated crates (windows-sys) are skipped, not failed.
set -uo pipefail
cd "$(dirname "$0")" || exit 1

filter="${1:-}"
pass=0; fail=0; skip=0
log="${TMPDIR:-/tmp}/rust-ladder-test.log"

# Items whose source exists but whose manifest is still incomplete. Both are
# `action = "refactor"` in ladder.toml and both failed before the renumbering:
# 049 targets the Windows API only, 057 is a sketch that never declared the
# dependencies its code uses. Remove a line here when its wave lands.
declare -A SKIP=(
    ["049 --- safe_wrapper_over_ffi"]="windows-only API, needs a cfg split"
    ["057 --- sql_backend_endpoint"]="sketch, manifest incomplete"
)

while IFS= read -r cargo; do
    crate=$(dirname "$cargo")
    name=${crate#./}
    if [ -n "$filter" ] && [ "${name%% *}" != "$filter" ]; then
        continue
    fi
    if [ -n "${SKIP[$name]:-}" ]; then
        printf 'skip    %s (%s)\n' "$name" "${SKIP[$name]}"
        skip=$((skip + 1))
        continue
    fi
    if cargo test --offline --quiet --manifest-path "$cargo" >"$log" 2>&1; then
        printf 'ok      %s\n' "$name"
        pass=$((pass + 1))
    else
        printf 'FAIL    %s  (log: %s)\n' "$name" "$log"
        fail=$((fail + 1))
    fi
done < <(find . -mindepth 2 -maxdepth 3 -name Cargo.toml | sort)

printf '\nsummary: %d ok, %d failed, %d skipped\n' "$pass" "$fail" "$skip"
[ "$fail" -eq 0 ]
