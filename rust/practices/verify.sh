#!/usr/bin/env bash
# Build and test every numbered Rust crate, in ladder order.
#
#   ./verify.sh            # all main-ladder items
#   ./verify.sh 030        # one number (prefix match)
#
# `extended/` is tested separately: those items exceed the main-ladder budget.
set -uo pipefail
cd "$(dirname "$0")" || exit 1

filter="${1:-}"
pass=0; fail=0; skip=0
log="${TMPDIR:-/tmp}/rust-ladder-test.log"

# Items that exist but cannot be tested yet. Empty on purpose: the mechanism is
# kept because a platform-gated item is a normal thing to have. Format:
# ["NNN --- slug"]="why"
declare -A SKIP=()

while IFS= read -r cargo; do
    crate=$(dirname "$cargo")
    name=${crate#./}
    case "$name" in
        extended/*) continue ;;
    esac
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
# One manifest per item: a workspace item keeps its members under the same
# numbered directory, so testing its root manifest covers every member.
done < <(find . -mindepth 2 -maxdepth 2 -name Cargo.toml | sort)

printf '\nsummary: %d ok, %d failed, %d skipped\n' "$pass" "$fail" "$skip"
[ "$fail" -eq 0 ]
