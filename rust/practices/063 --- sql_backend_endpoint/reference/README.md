# reference — non-compiled rocket prototype

`rocket_post_users.rs` is the task statement this item grew out of, written as the original
one-file rocket handler: validate a JSON `{name, age}` payload, reject with 400 on a missing
or ill-typed field, `name` over 32 characters, or `age` under 16, then call `Database::save`
and answer 201. The comment block at the top is the specification; the code below it is the
sketch.

The item itself is the SQL-backed endpoint under `src/`, which uses the ring buffer in
`src/ring.rs`. This file is reference only: no manifest, not compiled, skipped by
`verify.py`.
