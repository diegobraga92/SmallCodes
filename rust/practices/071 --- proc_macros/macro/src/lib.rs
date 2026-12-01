
use proc_macro::TokenStream;

#[proc_macro_derive(Describe)]
pub fn derive_describe(input: TokenStream) -> TokenStream {
    let source = input.to_string();
    let name = source
        .split_whitespace()
        .skip_while(|part| *part != "struct")
        .nth(1)
        .unwrap_or("Unknown")
        .trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_')
        .to_owned();
    format!(
        "impl crate::Describe for {name} {{ fn describe(&self) -> String {{ \"{name}\".to_string() }} }}"
    )
    .parse()
    .expect("generated impl must parse")
}
