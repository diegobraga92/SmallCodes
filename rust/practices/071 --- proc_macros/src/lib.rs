//! A derive macro implemented with only `proc_macro`, plus its consumer.

pub use ladder_proc_macro::Describe;

pub trait Describe {
    fn describe(&self) -> String;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Describe)]
    struct Widget;

    #[derive(Describe)]
    struct Gizmo;

    #[test]
    fn derive_uses_the_struct_name() {
        assert_eq!(Widget.describe(), "Widget");
        assert_eq!(Gizmo.describe(), "Gizmo");
    }
}
