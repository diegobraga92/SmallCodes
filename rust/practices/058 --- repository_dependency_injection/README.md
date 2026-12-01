# 058 · Repository trait with dependency injection

`UserService` depends on a `UserRepository` *trait*, so its rules are testable without a database, a spy can prove the
order of validation and I/O, and the backend can be picked at runtime without changing a line of business logic.

## Problem

- `UserRepository` — the seam: `find(id)`, `find_by_email(email)`, `insert(NewUser) -> User`, `update(User)`.
- `UserService<R: UserRepository>` — `register`, `rename`, `lookup`, with validation and the uniqueness rule.
- `ServiceError` — `InvalidEmail`, `InvalidName`, `EmailTaken`, `NotFound`, `Unavailable`.
- Two implementations: `InMemoryRepository` (production-shaped) and `SpyRepository` (call log + injectable failure).
- `UserService<Box<dyn UserRepository>>` must work: the backend a `main` picks from configuration.

## Interface

```rust
pub struct User { pub id: u64, pub email: String, pub name: String }
pub struct NewUser { pub email: String, pub name: String }
pub enum RepoError { Unavailable(String) }
pub enum ServiceError { InvalidEmail(String), InvalidName, EmailTaken(String), NotFound(u64), Unavailable(String) }

pub trait UserRepository {
    fn find(&self, id: u64) -> Result<Option<User>, RepoError>;
    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError>;
    fn insert(&mut self, new: NewUser) -> Result<User, RepoError>;
    fn update(&mut self, user: User) -> Result<(), RepoError>;
}
impl<R: UserRepository + ?Sized> UserRepository for Box<R> { /* forwarding */ }

pub struct UserService<R> { repo: R }
impl<R: UserRepository> UserService<R> {
    fn new(repo: R) -> Self;
    fn register(&mut self, email: &str, name: &str) -> Result<User, ServiceError>;
    fn rename(&mut self, id: u64, name: &str) -> Result<User, ServiceError>;
    fn lookup(&self, id: u64) -> Result<User, ServiceError>;
    fn repository(&self) -> &R;
}
```

## Why this design

1. **The id belongs to the store, so the trait has `insert(NewUser) -> User`, not `save(User)` with a caller-chosen
   id.** A service that allocated ids itself would need a `next_id` probe (the first draft did: a `find` loop, O(n) per
   insert, and a race in production) or a counter that duplicates the database's sequence. Letting `insert` answer with
   the stored row is exactly what `INSERT … RETURNING id` does — and it is why `rename` calls `update` separately: an
   update has an id already, an insert does not.
2. **Static dispatch by default, dynamic when configuration decides.** `UserService<R>` compiles the repository into
   the call site (inlineable, no vtable); `UserService<Box<dyn UserRepository>>` is the same code with `R` bound to a
   trait object. Both are tested (`a_boxed_repository_also_works`), so the "we might need `dyn` later" question is
   answered by a test rather than by guessing.
3. **`Box<dyn UserRepository>` does not implement `UserRepository`, and that surprises everyone once.** A boxed trait
   object is a pointer to the behaviour, not the behaviour; the four-line forwarding impl `for Box<R: ?Sized>` is what
   makes a boxed backend a backend. Item `047` builds the same forwarding for a newtype — same pattern, same surprise.
4. **Validation before I/O, proven by a spy that records calls.** `register` validates the email, then probes
   `find_by_email`, then inserts. `an_invalid_email_never_touches_the_repository` asserts the spy's trail is *empty*
   after five rejected addresses: if validation ever moves after the probe, the test fails immediately instead of
   quietly costing a round trip per bad request.
5. **The spy also pins the call *count*.** `a_register_is_exactly_two_calls_in_order` asserts
   `["find_by_email(..)", "insert(..)"]` — one uniqueness probe and one write. A future "lookup by email instead of
   find_by_email, then fetch the row to check it" refactor doubles the round trips and fails this test, which is the
   kind of regression that never shows up in an assert-on-the-result test.
6. **Failures are values.** `RepoError::Unavailable` converts into `ServiceError::Unavailable` via `From`, so a
   `?` in the service turns a store outage into a caller-visible error; `SpyRepository::failing()` makes that path
   reachable in one line, whereas a real database makes it rare enough to never be covered.
7. **The service owns the rules; the repository owns the rows.** `User` is a plain record with public fields because
   nothing in this crate could violate an invariant by mutating it — the validation is on the way in, and the only
   writer is `UserService`. (Item `061` makes the opposite choice for data that does have invariants: private fields
   and constructors that refuse.)

## Complexity

| operation | time | space |
|---|---|---|
| `register` | one `find_by_email` + one `insert`; the email scan is O(n) in the in-memory map, O(log n) with a unique index | O(1) |
| `find` (in-memory) | O(log n) — `BTreeMap` | O(1) |
| `find_by_email` (in-memory) | O(n) scan | O(1) |
| `rename` | one `find` + one `update` | O(1) |
| `register` (boxed) | +1 indirect call per method | O(1) |

The `find_by_email` scan is the honest cost of not maintaining a second index; a real repository puts a unique
constraint on `email` and the scan becomes an index probe. `SpyRepository` allocates a `String` per call — that is a
test double's budget, not production's.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Validation after the uniqueness probe | a round trip per malformed request, invisible in assert-on-result tests | `an_invalid_email_never_touches_the_repository` (empty trail) |
| A service-assigned id (`max + 1` probing) | O(n) per insert, and two concurrent writers pick the same id | `insert(NewUser) -> User` |
| Boxed backend without the forwarding impl | `Box<dyn UserRepository>: UserRepository` is not satisfied — the `main` that configures a backend does not compile | `a_boxed_repository_also_works` |
| Repository errors as panics | a store outage takes the process down instead of surfacing as `Unavailable` | `SpyRepository::failing()` + `a_repository_failure_reaches_the_caller` |
| Redundant reads (`find` + `find_by_email`) | two round trips where one is enough | `a_register_is_exactly_two_calls_in_order` |
| A shared global repository | one test's state leaks into the next; the suite passes alone and fails together | `two_services_with_different_backends_do_not_share_state` |
| `EmailTaken` checked with `==` on the raw input | `ANA@example.com` slips past `ana@example.com` | normalisation happens before the probe |
| A trait with a generic method | the trait stops being object-safe, so `Box<dyn …>` is impossible | the trait has no generics |

## Follow-ups

- **Async repositories.** `async fn` in traits is stable, but an `async` repository needs `Send` futures and a runtime;
  item `057` uses SQLx, and `051` shows the `tokio::sync::Semaphore` that would bound the connection pool.
- **Transactions.** `register` is two calls — a probe and a write — so two concurrent registrations can both pass the
  probe. The real fix is a unique index plus mapping the constraint violation to `EmailTaken`; the trait would grow a
  `insert_unique` that reports the conflict instead of a pre-flight `find_by_email`.
- **A `UnitOfWork`/`Resource` handle** instead of `&mut self` per method, so a service can span several repositories in
  one transaction.
- **`Arc<dyn UserRepository>` instead of `Box`** once the service is shared across threads: `Arc<R>` already implements
  the trait for a concrete `R`, but not for `dyn` — the same forwarding impl, one line different.
- **Fake vs spy vs stub.** This item uses a spy (call log) because the interesting assertion is about *ordering*. For a
  repository whose behaviour is complex, a fake (in-memory map) plus one spy for the ordering test is the cheaper pair.

## Drills

**S06 · Traits, generics and object safety.** Exercise: add `fn count(&self) -> Result<usize, RepoError>` to the trait
and watch only the two implementations need to change — then try `fn find_all<F: Fn(&User) -> bool>(&self, f: F)` and
watch the object-safety error at the `Box<dyn>` test. Then move the email validation *after* the `find_by_email` call
and predict which test fails before running it.

## Provenance

No seed snippet, `action = new`. The pattern is the repository/service split from the backend sketch (`system_backend_prep`,
items `052`/`057`), which put its SQL straight inside handlers; this item extracts the seam that sketch lacked and makes
the extract testable. Written for this item, including the spy, the two registered backends and the nine tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
