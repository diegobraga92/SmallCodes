//! A `UserService` that depends on a `UserRepository` *trait*, so the business rules are testable without a database.
//!
//! * **What dependency injection means in Rust.** Not a container, not a framework: the service stores a generic
//!   `R: UserRepository` and receives it in `new`. Every boundary the service needs — find, save, look up by email —
//!   is one method on that trait, so a test swaps in an in-memory map or a spy, and the service code does not change.
//! * **Static by default, dynamic when the choice is made at runtime.** `UserService<R>` is monomorphised: no vtable,
//!   no allocation, and the compiler inlines the repository. `UserService<Box<dyn UserRepository>>` *also* works
//!   because `R` is unconstrained — that is the version a `main` needs when the backend comes from configuration. The
//!   trait is object-safe on purpose (no generics, no `Self` returns), and `a_boxed_repository_also_works` pins both.
//! * **Validation happens before I/O, and a test proves the ordering.** `register` checks the email *before* it asks
//!   the repository whether the address is taken, and `an_invalid_email_never_touches_the_repository` uses a spy that
//!   panics on any call: a validation regression becomes an immediate, obvious failure instead of a wasted round trip.
//! * **A repository error is a value, not a panic.** `RepoError::Unavailable` reaches the caller as
//!   `ServiceError::Unavailable`, and the test injects a failing repository to walk that path — the path a real
//!   database makes rare and a test suite therefore never covers without a seam like this one.
//! * **The service owns no storage.** `User` has public fields because it is a plain record here; the *rules* (email
//!   shape, unique address, rename validation) live in `UserService`, which is the only thing that decides what a
//!   valid user is. A repository that could bypass those rules would be a second source of truth.

use std::collections::BTreeMap;

/// A stored user. A record, not an aggregate: it has no invariants of its own (see item 061 for the other choice).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: u64,
    pub email: String,
    pub name: String,
}

/// What a repository can fail with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoError {
    /// The backing store is unreachable (a dropped connection, a lock timeout).
    Unavailable(String),
}

/// The seam. Object-safe: four methods, no generics, no `Self` in a return type.
///
/// `insert` — not `save` — because identity is the store's business: an in-memory map assigns `max + 1`, a database
/// answers with `RETURNING id`. A service that picked ids itself would be a second source of truth and would race.
pub trait UserRepository {
    fn find(&self, id: u64) -> Result<Option<User>, RepoError>;
    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError>;
    fn insert(&mut self, new: NewUser) -> Result<User, RepoError>;
    fn update(&mut self, user: User) -> Result<(), RepoError>;
}

/// What the service knows how to build: everything except the id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser {
    pub email: String,
    pub name: String,
}

/// What the caller of the service can get wrong or be told about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    /// No `@`, or nothing on one side of it.
    InvalidEmail(String),
    /// The name is empty or only whitespace.
    InvalidName,
    /// Another user already holds that address.
    EmailTaken(String),
    NotFound(u64),
    Unavailable(String),
}

impl From<RepoError> for ServiceError {
    fn from(error: RepoError) -> Self {
        match error {
            RepoError::Unavailable(why) => ServiceError::Unavailable(why),
        }
    }
}

/// The business rules, with storage behind a trait.
pub struct UserService<R> {
    repo: R,
}

impl<R: UserRepository> UserService<R> {
    pub fn new(repo: R) -> Self {
        Self { repo }
    }

    /// Validates, rejects a duplicate address, then stores. The order is deliberate: validation is free, a round
    /// trip is not.
    pub fn register(&mut self, email: &str, name: &str) -> Result<User, ServiceError> {
        let email = email.trim().to_lowercase();
        validate_email(&email).map_err(|()| ServiceError::InvalidEmail(email.clone()))?;
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(ServiceError::InvalidName);
        }
        if self.repo.find_by_email(&email)?.is_some() {
            return Err(ServiceError::EmailTaken(email));
        }
        let user = self.repo.insert(NewUser { email, name })?;
        Ok(user)
    }

    pub fn rename(&mut self, id: u64, name: &str) -> Result<User, ServiceError> {
        let name = name.trim().to_owned();
        if name.is_empty() {
            return Err(ServiceError::InvalidName);
        }
        let mut user = self.repo.find(id)?.ok_or(ServiceError::NotFound(id))?;
        user.name = name;
        self.repo.update(user.clone())?;
        Ok(user)
    }

    pub fn lookup(&self, id: u64) -> Result<User, ServiceError> {
        self.repo.find(id)?.ok_or(ServiceError::NotFound(id))
    }

    /// Borrows the repository: a test asserts on the spy's call log without the service handing it back.
    pub fn repository(&self) -> &R {
        &self.repo
    }
}

fn validate_email(email: &str) -> Result<(), ()> {
    let Some((local, domain)) = email.split_once('@') else {
        return Err(());
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') || !domain.contains('.') {
        return Err(());
    }
    Ok(())
}

/// `Box<dyn UserRepository>` does **not** implement `UserRepository` — a boxed trait object is a *pointer* to the
/// behaviour, not the behaviour. One forwarding impl makes every boxed backend a backend, which is what lets
/// `UserService<Box<dyn UserRepository>>` exist. (Item 047 builds the same forwarding for a newtype over a `dyn`
/// reference; the pattern and the surprise are identical.)
impl<R: UserRepository + ?Sized> UserRepository for Box<R> {
    fn find(&self, id: u64) -> Result<Option<User>, RepoError> {
        (**self).find(id)
    }

    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        (**self).find_by_email(email)
    }

    fn insert(&mut self, new: NewUser) -> Result<User, RepoError> {
        (**self).insert(new)
    }

    fn update(&mut self, user: User) -> Result<(), RepoError> {
        (**self).update(user)
    }
}

/// The production-shaped implementation: a map, and an id counter that stands in for a sequence.
#[derive(Debug, Default)]
pub struct InMemoryRepository {
    users: BTreeMap<u64, User>,
    next_id: u64,
}

impl InMemoryRepository {
    pub fn new() -> Self {
        Self {
            users: BTreeMap::new(),
            next_id: 1,
        }
    }

    pub fn len(&self) -> usize {
        self.users.len()
    }

    pub fn is_empty(&self) -> bool {
        self.users.is_empty()
    }
}

impl UserRepository for InMemoryRepository {
    fn find(&self, id: u64) -> Result<Option<User>, RepoError> {
        Ok(self.users.get(&id).cloned())
    }

    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        Ok(self.users.values().find(|u| u.email == email).cloned())
    }

    fn insert(&mut self, new: NewUser) -> Result<User, RepoError> {
        let user = User {
            id: self.next_id,
            email: new.email,
            name: new.name,
        };
        self.next_id += 1;
        self.users.insert(user.id, user.clone());
        Ok(user)
    }

    fn update(&mut self, user: User) -> Result<(), RepoError> {
        self.users.insert(user.id, user);
        Ok(())
    }
}

/// The test double that makes the ordering of validation and I/O assertable, and that can fail on demand.
///
/// `trail` is the whole point: it records every call the service made, so a test can say "three calls, in this order"
/// instead of "the result looked right".
#[derive(Debug, Default)]
pub struct SpyRepository {
    users: BTreeMap<u64, User>,
    next_id: u64,
    pub trail: std::cell::RefCell<Vec<String>>,
    /// Fails every call once set, so the `Unavailable` path is reachable without a broken database.
    pub fail: std::cell::Cell<bool>,
}

impl SpyRepository {
    pub fn new() -> Self {
        Self {
            users: BTreeMap::new(),
            next_id: 1,
            trail: std::cell::RefCell::new(Vec::new()),
            fail: std::cell::Cell::new(false),
        }
    }

    pub fn failing() -> Self {
        let repo = Self::new();
        repo.fail.set(true);
        repo
    }

    fn record(&self, call: String) -> Result<(), RepoError> {
        self.trail.borrow_mut().push(call);
        if self.fail.get() {
            Err(RepoError::Unavailable(String::from("connection reset")))
        } else {
            Ok(())
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.trail.borrow().clone()
    }
}

impl UserRepository for SpyRepository {
    fn find(&self, id: u64) -> Result<Option<User>, RepoError> {
        self.record(format!("find({id})"))?;
        Ok(self.users.get(&id).cloned())
    }

    fn find_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        self.record(format!("find_by_email({email})"))?;
        Ok(self.users.values().find(|u| u.email == email).cloned())
    }

    fn insert(&mut self, new: NewUser) -> Result<User, RepoError> {
        self.record(format!("insert({})", new.email))?;
        let user = User {
            id: self.next_id,
            email: new.email,
            name: new.name,
        };
        self.next_id += 1;
        self.users.insert(user.id, user.clone());
        Ok(user)
    }

    fn update(&mut self, user: User) -> Result<(), RepoError> {
        self.record(format!("update({})", user.id))?;
        self.users.insert(user.id, user);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_stores_a_normalised_user() {
        let mut service = UserService::new(InMemoryRepository::new());
        let user = service
            .register("  Ana@Example.COM ", " Ana Maria ")
            .expect("a valid user");
        assert_eq!(user.email, "ana@example.com", "trimmed and lowercased");
        assert_eq!(user.name, "Ana Maria", "trimmed, not collapsed");
        assert_eq!(user.id, 1);
        assert_eq!(service.repository().len(), 1);
        assert_eq!(service.lookup(1).expect("stored"), user);
    }

    #[test]
    fn an_invalid_email_never_touches_the_repository() {
        // The spy records calls; a validation regression shows up as a non-empty trail, not as a slower test.
        let mut service = UserService::new(SpyRepository::new());
        for bad in ["ana", "ana@", "@example.com", "ana@example", "a@b@c.com"] {
            assert_eq!(
                service.register(bad, "Ana"),
                Err(ServiceError::InvalidEmail(bad.trim().to_lowercase())),
                "rejected: {bad}"
            );
        }
        assert!(
            service.repository().calls().is_empty(),
            "no I/O before validation: {:?}",
            service.repository().calls()
        );
    }

    #[test]
    fn an_empty_name_is_rejected_without_io_either() {
        let mut service = UserService::new(SpyRepository::new());
        assert_eq!(
            service.register("ana@example.com", "   "),
            Err(ServiceError::InvalidName)
        );
        assert!(service.repository().calls().is_empty());
    }

    #[test]
    fn a_register_is_exactly_two_calls_in_order() {
        let mut service = UserService::new(SpyRepository::new());
        service.register("ana@example.com", "Ana").expect("valid");
        assert_eq!(
            service.repository().calls(),
            vec![
                String::from("find_by_email(ana@example.com)"),
                String::from("insert(ana@example.com)"),
            ],
            "one uniqueness probe, then one write — no redundant round trips"
        );
    }

    #[test]
    fn a_duplicate_address_is_refused_before_inserting() {
        let mut service = UserService::new(SpyRepository::new());
        service.register("ana@example.com", "Ana").expect("first");
        let error = service
            .register("ANA@example.com", "Impostor")
            .expect_err("same address");
        assert_eq!(
            error,
            ServiceError::EmailTaken(String::from("ana@example.com"))
        );
        let calls = service.repository().calls();
        assert_eq!(calls.last().unwrap(), "find_by_email(ana@example.com)");
        assert!(
            !calls
                .iter()
                .any(|c| c.starts_with("insert") && c.contains("impostor")),
            "{calls:?}"
        );
    }

    #[test]
    fn rename_reads_then_writes() {
        let mut service = UserService::new(SpyRepository::new());
        let user = service.register("ana@example.com", "Ana").expect("valid");
        let renamed = service.rename(user.id, "Ana Maria").expect("exists");
        assert_eq!(renamed.name, "Ana Maria");
        assert_eq!(
            service.repository().calls()[2..].to_vec(),
            vec![String::from("find(1)"), String::from("update(1)")]
        );
        assert_eq!(
            service.rename(99, "Nobody"),
            Err(ServiceError::NotFound(99))
        );
        assert_eq!(service.rename(user.id, " "), Err(ServiceError::InvalidName));
    }

    #[test]
    fn a_repository_failure_reaches_the_caller() {
        let mut service = UserService::new(SpyRepository::failing());
        let error = service
            .register("ana@example.com", "Ana")
            .expect_err("the store is down");
        assert_eq!(
            error,
            ServiceError::Unavailable(String::from("connection reset"))
        );
        assert_eq!(
            service.lookup(1),
            Err(ServiceError::Unavailable(String::from("connection reset")))
        );
    }

    #[test]
    fn a_boxed_repository_also_works() {
        // Same service code, backend chosen at runtime: `R` is unconstrained, so `Box<dyn UserRepository>` is a valid
        // `R` and the trait is object-safe.
        let backend: Box<dyn UserRepository> = Box::new(InMemoryRepository::new());
        let mut service = UserService::new(backend);
        let user = service.register("ana@example.com", "Ana").expect("valid");
        assert_eq!(user.id, 1);
        assert_eq!(service.lookup(1).expect("stored").email, "ana@example.com");
    }

    #[test]
    fn two_services_with_different_backends_do_not_share_state() {
        let mut a = UserService::new(InMemoryRepository::new());
        let mut b = UserService::new(InMemoryRepository::new());
        a.register("ana@example.com", "Ana").expect("valid");
        // The same address is free in `b`: the seam is per-service, so a test cannot leak state into another test.
        assert!(b.register("ana@example.com", "Ana").is_ok());
        assert_eq!(a.repository().len(), 1);
        assert_eq!(b.repository().len(), 1);
    }
}
