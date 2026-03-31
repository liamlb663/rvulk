use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, DeriveInput};

/// Registers a GfxTest struct with the global test registry.
///
/// The type must implement `Default`
///
/// # Example
/// #[gfx_test]
/// #[derive(Default)]
/// pub struct MyTest {}
#[proc_macro_attribute]
pub fn gfx_test(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input = parse_macro_input!(item as DeriveInput);
    let name = &input.ident;

    TokenStream::from(quote! {
        #input

        inventory::submit! {
            crate::registry::TestEntry(|| Box::new(<#name as Default>::default()))
        }
    })
}
