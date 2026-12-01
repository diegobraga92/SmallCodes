//! Demo: heterogeneous plugins behind `Box<dyn Plugin>`, looked up by name, chained, and shared across threads.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use trait_object_plugin_system::{Plugin, PluginError, Registry};

struct Uppercase;
impl Plugin for Uppercase {
    fn name(&self) -> &'static str {
        "uppercase"
    }
    fn transform(&self, input: &str) -> Result<String, PluginError> {
        Ok(input.to_uppercase())
    }
}

struct Trim;
impl Plugin for Trim {
    fn name(&self) -> &'static str {
        "trim"
    }
    fn transform(&self, input: &str) -> Result<String, PluginError> {
        Ok(input.trim().to_owned())
    }
}

struct Bang;
impl Plugin for Bang {
    fn name(&self) -> &'static str {
        "bang"
    }
    fn transform(&self, input: &str) -> Result<String, PluginError> {
        Ok(format!("{input}!"))
    }
}

/// Stateful: the registry only hands out `&self`, so the counter lives behind an atomic.
struct Counting(Arc<AtomicUsize>);
impl Plugin for Counting {
    fn name(&self) -> &'static str {
        "counting"
    }
    fn transform(&self, input: &str) -> Result<String, PluginError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(input.to_owned())
    }
}

fn main() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut registry = Registry::new();
    registry.register(Trim).expect("unique");
    registry.register(Uppercase).expect("unique");
    registry.register(Bang).expect("unique");

    println!("registered: {:?}", registry.names().collect::<Vec<_>>());
    println!("one plugin:  {:?}", registry.run("uppercase", "  ana  "));
    println!("the chain:   {:?}", registry.run_all("  ana  "));
    for name in registry.names() {
        println!(
            "  {name:>9} is a {}",
            registry.concrete_type(name).expect("known")
        );
    }

    // Order is part of the contract: registering `bang` first changes the result.
    let mut reversed = Registry::new();
    reversed.register(Bang).expect("unique");
    reversed.register(Trim).expect("unique");
    println!(
        "\nsame plugins, other order: {:?}",
        reversed.run_all("  ana  ")
    );

    // Duplicate and unknown names are refusals, not silent shadowing.
    println!("\nduplicate: {:?}", registry.register(Trim));
    println!("unknown:   {:?}", registry.run("nope", "x"));

    // A registry is `Send + Sync`; the stateful plugin counts every call, from four threads.
    let mut shared = Registry::new();
    shared
        .register(Counting(Arc::clone(&calls)))
        .expect("unique");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..10 {
                    shared.run("counting", "abc").expect("known");
                }
            });
        }
    });
    println!(
        "\ncounting plugin saw {} calls across 4 threads",
        calls.load(Ordering::SeqCst)
    );
}
