# reference — non-compiled actix prototype

`rust_actix.rs` is the original single-file actix-web sketch (its `Cargo.toml` is preserved
as a block comment at the top: actix-web 4, `jsonwebtoken`, `reqwest`). It is kept for the
handler/extractor shape and the JWT middleware sketch, not as the item's solution: the item
has two real crates beside this directory, `axum/` and `actix/`, which are what `verify.sh`
builds.

Nothing here is compiled — the file is outside any crate's `src/` and `verify.py` skips
`reference/` when it looks for manifests.
