//! A `#[derive(Describe)]` proc macro. It implements the *crate-local* `Describe`
//! trait (which must be in scope at the use site) with a `describe` method that
//! returns the type's name via `stringify!`.

use proc_macro::TokenStream;

use quote::quote;

/// Derive `impl Describe for <Type>` returning `stringify!(<Type>)`.
#[proc_macro_derive(Describe)]
pub fn describe(input: TokenStream) -> TokenStream {
    let ast = syn::parse_macro_input!(input as syn::DeriveInput);
    let name = ast.ident;
    let expanded = quote! {
        impl Describe for #name {
            fn describe(&self) -> &'static str {
                stringify!(#name)
            }
        }
    };
    expanded.into()
}
