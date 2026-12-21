//! Implementation of `#[derive(IntoObject)]`.

use quote::quote;
use syn::{Data, DeriveInput, Fields};

pub(crate) fn derive(input: DeriveInput) -> proc_macro2::TokenStream {
    let name = input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    // Parse optional helper attribute: `#[into_object(expr = "...")]` or `#[into_object(field = "...")]`
    let mut attr_expr: Option<syn::LitStr> = None;
    let mut attr_field: Option<syn::Ident> = None;
    for attr in &input.attrs {
        if attr.path().is_ident("into_object")
            && let syn::Meta::List(list) = &attr.meta
        {
            let tokens_string = list.tokens.to_string();
            if let Some(idx) = tokens_string.find("expr")
                && let Some(q1) = tokens_string[idx..].find('"')
            {
                let rest = &tokens_string[idx + q1 + 1..];
                if let Some(q2) = rest.find('"') {
                    let val = &rest[..q2];
                    attr_expr = Some(syn::LitStr::new(val, proc_macro2::Span::call_site()));
                }
            }
            if let Some(idx) = tokens_string.find("field")
                && let Some(q1) = tokens_string[idx..].find('"')
            {
                let rest = &tokens_string[idx + q1 + 1..];
                if let Some(q2) = rest.find('"') {
                    let val = &rest[..q2];
                    if let Ok(id) = syn::parse_str::<syn::Ident>(val) {
                        attr_field = Some(id);
                    }
                }
            }
        }
    }

    let body = match input.data {
        Data::Struct(ref s) => match &s.fields {
            // User provided an `expr` override
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 && attr_expr.is_some() => {
                let expr = attr_expr.unwrap().value();
                let tokens: proc_macro2::TokenStream =
                    expr.parse().expect("failed to parse into_object expr");
                tokens
            }
            Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                quote! { self.0.into() }
            }
            // User provided a `field` override for a named struct
            Fields::Named(fields) if attr_field.is_some() => {
                let chosen = attr_field.as_ref().unwrap();
                let actual_field = fields
                    .named
                    .iter()
                    .find(|f| f.ident.as_ref().map(|i| i == chosen).unwrap_or(false))
                    .expect("specified field not found");
                let field = actual_field.ident.as_ref().unwrap();
                quote! { self.#field.into() }
            }
            _ => quote! { self.into() },
        },
        _ => {
            return quote! {
                compile_error!("IntoObject can only be derived for structs");
            };
        }
    };
    quote! {
        impl #impl_generics ::snow_ui::IntoObject for #name #ty_generics #where_clause {
            fn into_object(self) -> ::snow_ui::Object {
                #body
            }
        }
    }
}
