//! Consumes the `#[derive(Describe)]` proc macro from the sibling `ladder_derive`
//! crate. The trait lives here (so the derive's generated `impl Describe for ..`
//! resolves), and the macro fills in the body.

/// A trait the derive macro implements. The provided `shout` method builds on the
/// generated `describe`.
pub trait Describe {
    fn describe(&self) -> &'static str;

    fn shout(&self) -> String {
        self.describe().to_uppercase()
    }
}

#[derive(ladder_derive::Describe)]
pub struct Widget;

#[derive(ladder_derive::Describe)]
pub struct Gadget {
    pub id: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_fills_in_the_type_name() {
        assert_eq!(Widget.describe(), "Widget");
        assert_eq!(Gadget { id: 1 }.describe(), "Gadget");
    }

    #[test]
    fn provided_method_builds_on_derive() {
        assert_eq!(Widget.shout(), "WIDGET");
    }
}
