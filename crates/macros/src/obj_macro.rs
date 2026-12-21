//! Implementation of the `obj!` proc macro.

use quote::quote;

/// Logic for `obj!(...)`.
///
/// Two modes:
/// - **Item mode**: `obj! { struct Foo { ... } }` — emits the struct and a stub `IntoObject` impl.
/// - **Expression mode**: `obj!(EXPR)` — adds `.. default()` to struct literals, wraps Form
///   submit handlers, then delegates to `__list_item!` for final processing.
pub(crate) fn expand(input: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    // Try to parse as a struct item first.
    if let Ok(item) = syn::parse2::<syn::ItemStruct>(input.clone()) {
        let name = &item.ident;
        return quote! {
            #item
            impl ::snow_ui::IntoObject for #name {
                fn into_object(self) -> ::snow_ui::Object {
                    unimplemented!("IntoObject not implemented for {}", stringify!(#name));
                }
            }
        };
    }

    // Otherwise parse as an expression.
    match syn::parse2::<syn::Expr>(input) {
        Ok(expr) => {
            quote! {
                {
                    #[allow(clippy::needless_update)]
                    let __snow_ui_object = ::snow_ui_macros::__list_item!(#expr).into();
                    __snow_ui_object
                }
            }
        }
        Err(_) => {
            let msg = "obj! must be used either with a struct definition or an expression";
            syn::Error::new(proc_macro2::Span::call_site(), msg).to_compile_error()
        }
    }
}
