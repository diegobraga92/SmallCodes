//! A plugin registry: heterogeneous implementations behind `Box<dyn Plugin>`, chosen by name at runtime.
//!
//! * **Why a trait object and not a generic.** A registry holds *many different* types in one `Vec`. A generic
//!   `Registry<P: Plugin>` can only ever hold one, so the type is erased exactly here — at the storage boundary — and
//!   nowhere else. `Vec<Box<dyn Plugin>>` is the honest representation of "a set of behaviours I did not know about
//!   when I wrote this file".
//! * **`Send + Sync` as supertraits, not as an afterthought.** A registry shared across request handlers must be
//!   usable from several threads, so `trait Plugin: Send + Sync` puts the obligation on the implementor and one
//!   `thread::scope` test pins it. Adding the bound later is a breaking change to every plugin.
//! * **`&self`, never `&mut self`.** Plugins run concurrently, so state goes behind a `Mutex` inside the plugin; a
//!   `&mut self` signature would force the registry to hand out exclusive access to the whole plugin, which is the
//!   same as making the registry single-threaded. `CountingPlugin` in the tests shows the pattern.
//! * **Duplicate names are refused.** `run("uppercase", ..)` must resolve to exactly one plugin, otherwise the
//!   behaviour of a deployment depends on registration order — a bug that only appears when two crates register the
//!   same name. `register` returns `Err(Duplicate)` instead of shadowing.
//! * **The chain stops at the first error.** `run_all` is a pipeline, so a failure must not be fed into the next
//!   plugin as if it were data; `PluginError` carries the plugin's name so the log says *which* stage failed.
//! * **No `unsafe`, no downcasting, and the erasure is total.** `type_name_of_val` on a `&dyn Plugin` answers
//!   `dyn …Plugin`, not the implementor — so the diagnostics table is filled in `register`, the only place the concrete
//!   type is still known. Real downcasting would need `Any` and a `&dyn Plugin` → `&dyn Any` cast; this design avoids
//!   needing either by keeping every behaviour inside the trait.

use std::collections::BTreeMap;

/// A transformation, named so the registry can find it.
pub trait Plugin: Send + Sync {
    /// Stable, unique, and `'static`: it is used as a key, so a freshly allocated `String` per call would be waste.
    fn name(&self) -> &'static str;
    /// Takes `&str`, returns a new `String`: a plugin may widen its input, so it cannot borrow it.
    fn transform(&self, input: &str) -> Result<String, PluginError>;
}

/// A plugin refused the input. The plugin's name is part of the error because a chain of ten has no other way to say
/// which stage broke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError {
    pub plugin: &'static str,
    pub why: String,
}

impl PluginError {
    pub fn new(plugin: &'static str, why: impl Into<String>) -> Self {
        Self {
            plugin,
            why: why.into(),
        }
    }
}

/// What `register` can refuse. The name is `&'static str` because a duplicate name came *from* a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    Duplicate(&'static str),
}

/// What running a named plugin can go wrong. Two variants, because "no such plugin" and "the plugin failed" are
/// different bugs with different fixes — collapsing them into one `Unknown` is how a 500 gets logged as a 404.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// The caller asked for a name that is not registered, so the name is owned (it came from outside).
    Unknown(String),
    /// A plugin ran and refused the input.
    Plugin(PluginError),
}

impl From<PluginError> for RunError {
    fn from(error: PluginError) -> Self {
        RunError::Plugin(error)
    }
}

/// The heterogeneous collection. `Box<dyn Plugin>` erases the concrete type; the index keeps lookup by name O(log n)
/// without scanning, and holds the *same* order as the `Vec` so a chain is deterministic.
///
/// `concrete` exists because the erasure is total: `std::any::type_name_of_val(&*plugin)` on a `&dyn Plugin` answers
/// `dyn trait_object_plugin_system::Plugin`, not `Uppercase` — measured, not assumed. The only place the concrete type
/// is still known is `register`, so that is where the name is captured.
#[derive(Default)]
pub struct Registry {
    plugins: Vec<Box<dyn Plugin>>,
    index: BTreeMap<&'static str, usize>,
    concrete: Vec<&'static str>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a plugin. `P: Plugin + 'static` — the `'static` is what allows the `Box<dyn Plugin + 'static>` coercion,
    /// and it is also what lets `type_name::<P>()` hand out a `&'static str` for the diagnostics table.
    pub fn register<P: Plugin + 'static>(&mut self, plugin: P) -> Result<(), RegistryError> {
        let name = plugin.name();
        if self.index.contains_key(name) {
            return Err(RegistryError::Duplicate(name));
        }
        self.index.insert(name, self.plugins.len());
        self.plugins.push(Box::new(plugin));
        self.concrete.push(std::any::type_name::<P>());
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.plugins.iter().map(|p| p.name())
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    /// The trait object itself, for callers that want to keep it rather than run it once.
    pub fn get(&self, name: &str) -> Result<&dyn Plugin, RunError> {
        let position = self
            .index
            .get(name)
            .ok_or_else(|| RunError::Unknown(name.to_owned()))?;
        Ok(&*self.plugins[*position])
    }

    /// Runs one plugin by name.
    pub fn run(&self, name: &str, input: &str) -> Result<String, RunError> {
        let plugin = self.get(name)?;
        Ok(plugin.transform(input)?)
    }

    /// Runs every plugin in registration order, feeding each result to the next. Stops at the first failure: a
    /// half-transformed string is not data any plugin should see.
    pub fn run_all(&self, input: &str) -> Result<String, PluginError> {
        let mut current = input.to_owned();
        for plugin in &self.plugins {
            current = plugin.transform(&current)?;
        }
        Ok(current)
    }

    /// The concrete type behind the `dyn`, captured at registration — the one thing a trait object forgets.
    pub fn concrete_type(&self, name: &str) -> Result<&'static str, RunError> {
        let position = self
            .index
            .get(name)
            .ok_or_else(|| RunError::Unknown(name.to_owned()))?;
        Ok(self.concrete[*position])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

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

    struct Reverse;
    impl Plugin for Reverse {
        fn name(&self) -> &'static str {
            "reverse"
        }
        fn transform(&self, input: &str) -> Result<String, PluginError> {
            Ok(input.chars().rev().collect())
        }
    }

    /// Appends a marker, so the chain's *order* is visible in the output.
    struct Bang;
    impl Plugin for Bang {
        fn name(&self) -> &'static str {
            "bang"
        }
        fn transform(&self, input: &str) -> Result<String, PluginError> {
            Ok(format!("{input}!"))
        }
    }

    /// Refuses short input, so the chain's error path is reachable.
    struct RequireLong;
    impl Plugin for RequireLong {
        fn name(&self) -> &'static str {
            "require_long"
        }
        fn transform(&self, input: &str) -> Result<String, PluginError> {
            if input.chars().count() < 3 {
                Err(PluginError::new(
                    "require_long",
                    "input shorter than 3 characters",
                ))
            } else {
                Ok(input.to_owned())
            }
        }
    }

    /// Interior mutability: the registry only ever hands out `&dyn Plugin`, so state lives behind an atomic (or a
    /// `Mutex`). The counter is shared with the test so the assertion can see it.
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

    fn registry() -> Registry {
        let mut registry = Registry::new();
        registry.register(Uppercase).expect("unique");
        registry.register(Trim).expect("unique");
        registry.register(Reverse).expect("unique");
        registry
    }

    #[test]
    fn one_vec_holds_three_different_types() {
        let registry = registry();
        assert_eq!(
            registry.len(),
            3,
            "heterogeneous storage: the type was erased here"
        );
        assert_eq!(
            registry.names().collect::<Vec<_>>(),
            vec!["uppercase", "trim", "reverse"],
            "registration order is preserved"
        );
        assert_eq!(registry.run("uppercase", "ana").expect("known"), "ANA");
        assert_eq!(registry.run("reverse", "abc").expect("known"), "cba");
    }

    #[test]
    fn a_duplicate_name_is_refused() {
        let mut registry = Registry::new();
        registry.register(Uppercase).expect("first");
        assert_eq!(
            registry.register(Uppercase),
            Err(RegistryError::Duplicate("uppercase"))
        );
        assert_eq!(registry.len(), 1, "the second copy was not stored");
    }

    #[test]
    fn the_chain_runs_in_registration_order() {
        // Order is observable: `reverse` then `bang` and `bang` then `reverse` cannot produce the same string.
        let mut forward = Registry::new();
        forward.register(Reverse).expect("unique");
        forward.register(Bang).expect("unique");
        assert_eq!(forward.run_all("abc").expect("chain"), "cba!");

        let mut backward = Registry::new();
        backward.register(Bang).expect("unique");
        backward.register(Reverse).expect("unique");
        assert_eq!(backward.run_all("abc").expect("chain"), "!cba");
    }

    #[test]
    fn the_chain_stops_at_the_first_failure() {
        struct Tattletale(Arc<AtomicUsize>);
        impl Plugin for Tattletale {
            fn name(&self) -> &'static str {
                "tattletale"
            }
            fn transform(&self, input: &str) -> Result<String, PluginError> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(input.to_owned())
            }
        }
        let after_the_failure = Arc::new(AtomicUsize::new(0));
        let mut registry = Registry::new();
        registry.register(Trim).expect("unique");
        registry.register(RequireLong).expect("unique");
        registry
            .register(Tattletale(Arc::clone(&after_the_failure)))
            .expect("unique");

        let error = registry
            .run_all(" ab ")
            .expect_err("too short once trimmed");
        assert_eq!(
            error.plugin, "require_long",
            "the error names the stage that failed"
        );
        assert_eq!(error.why, "input shorter than 3 characters");
        assert_eq!(
            after_the_failure.load(Ordering::SeqCst),
            0,
            "a plugin after the failure never sees a half-transformed value"
        );
        assert_eq!(registry.run_all(" abc ").expect("long enough"), "abc");
    }

    #[test]
    fn a_registry_is_shared_across_threads() {
        // `Plugin: Send + Sync` is what makes `&Registry` cross a scope; without the supertraits this does not compile.
        let calls = Arc::new(AtomicUsize::new(0));
        let mut registry = Registry::new();
        registry
            .register(Counting(Arc::clone(&calls)))
            .expect("unique");
        registry.register(Uppercase).expect("unique");
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..25 {
                        registry.run("counting", "abc").expect("known");
                        registry.run("uppercase", "abc").expect("known");
                    }
                });
            }
        });
        assert_eq!(
            calls.load(Ordering::SeqCst),
            100,
            "every call on every thread was counted"
        );
        assert_eq!(registry.run_all("abc").expect("chain"), "ABC");
    }

    #[test]
    fn a_stateful_plugin_keeps_its_state_between_calls() {
        let calls = Arc::new(AtomicUsize::new(0));
        let mut registry = Registry::new();
        registry
            .register(Counting(Arc::clone(&calls)))
            .expect("unique");
        for _ in 0..3 {
            registry.run("counting", "abcd").expect("known");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        // `get` returns the trait object itself; the state is inside it, reachable only through `&self`.
        assert_eq!(registry.get("counting").expect("known").name(), "counting");
    }

    #[test]
    fn the_concrete_type_is_still_recoverable_for_diagnostics() {
        let registry = registry();
        let name = registry.concrete_type("uppercase").expect("known");
        assert!(name.ends_with("Uppercase"), "got {name}");
        assert!(
            name.contains("trait_object_plugin_system"),
            "the module path is part of the name: {name}"
        );

        // And here is *why* registration captures it: asking the trait object itself gets the erased type back.
        let plugin: &dyn Plugin = registry.get("uppercase").expect("known");
        let erased = std::any::type_name_of_val(plugin);
        assert!(
            erased.starts_with("dyn "),
            "the `dyn` does not know its implementor: {erased}"
        );
    }

    #[test]
    fn an_empty_registry_passes_input_through() {
        let registry = Registry::new();
        assert!(registry.is_empty());
        assert_eq!(
            registry.run_all("unchanged").expect("no plugins"),
            "unchanged"
        );
    }
}
