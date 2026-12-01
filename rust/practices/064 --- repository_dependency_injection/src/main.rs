//! Demo: the same service over three backends — in-memory, a failing one, and a boxed `dyn` chosen at runtime.

use repository_dependency_injection::{
    InMemoryRepository, ServiceError, SpyRepository, UserRepository, UserService,
};

fn main() {
    // --- the happy path ------------------------------------------------------------
    let mut service = UserService::new(InMemoryRepository::new());
    let ana = service
        .register("  Ana@Example.COM ", " Ana ")
        .expect("valid");
    println!("registered: {ana:?}");
    println!("lookup(1):  {:?}", service.lookup(1));

    // --- the rules, and the calls that enforce them --------------------------------
    println!(
        "\nduplicate: {:?}",
        service.register("ana@example.com", "Impostor")
    );
    println!("bad email: {:?}", service.register("not-an-email", "Ana"));
    println!("bad name:  {:?}", service.register("bo@example.com", "   "));

    let mut spy_service = UserService::new(SpyRepository::new());
    spy_service
        .register("ana@example.com", "Ana")
        .expect("valid");
    println!(
        "\ncall trail for one register: {:?}",
        spy_service.repository().calls()
    );

    // --- a backend that is down ----------------------------------------------------
    let mut broken = UserService::new(SpyRepository::failing());
    match broken.register("ana@example.com", "Ana") {
        Err(ServiceError::Unavailable(why)) => println!("\nthe store is down: {why}"),
        other => println!("\nunexpected: {other:?}"),
    }

    // --- the same code, the backend chosen at runtime ------------------------------
    let backend: Box<dyn UserRepository> = if std::env::var("USE_SPY").is_ok() {
        println!("\nUSE_SPY set: using the spy backend");
        Box::new(SpyRepository::new())
    } else {
        println!("\nno USE_SPY: using the in-memory backend");
        Box::new(InMemoryRepository::new())
    };
    let mut boxed = UserService::new(backend);
    println!(
        "boxed service registered: {:?}",
        boxed.register("bo@example.com", "Bo")
    );
}
