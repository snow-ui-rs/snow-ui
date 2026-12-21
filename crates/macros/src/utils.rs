//! Shared helpers used by multiple macro implementations.

use quote::quote;

/// Returns `true` if `path`'s last segment is `"Form"`.
pub(crate) fn is_form_path(path: &syn::Path) -> bool {
    path.segments
        .last()
        .map(|s| s.ident == "Form")
        .unwrap_or(false)
}

/// Recursively walk an expression tree and add `.. ::snow_ui::prelude::default()`
/// to struct literals that don't already have a `..rest`, and wrap `Form.submit_handler`
/// bare paths with `Arc::new(...)`.
pub(crate) fn add_defaults_to_expr(e: &mut syn::Expr) {
    match e {
        syn::Expr::Struct(es) => {
            // First recurse into fields so nested struct literals are also handled.
            for field in es.fields.iter_mut() {
                add_defaults_to_expr(&mut field.expr);
            }

            // Preserve literal syntax and convert owned strings once at the DSL boundary.
            if es
                .path
                .segments
                .last()
                .is_some_and(|s| s.ident == "Text" || s.ident == "Button")
            {
                for field in &mut es.fields {
                    if let syn::Member::Named(name) = &field.member
                        && name == "text"
                        && !matches!(&field.expr, syn::Expr::MethodCall(call) if call.method == "into")
                    {
                        let value = &field.expr;
                        field.expr = syn::parse_quote!((#value).into());
                        field.colon_token = Some(Default::default());
                    }
                }
            }

            // Wrap Form submit_handler bare paths.
            if is_form_path(&es.path) {
                for field in es.fields.iter_mut() {
                    if let syn::Member::Named(ident) = &field.member
                        && ident == "submit_handler"
                        && let syn::Expr::Path(_) = &field.expr
                    {
                        let orig = &field.expr;
                        field.expr = syn::parse2(quote! {
                            std::sync::Arc::new(
                                |form: &::snow_ui::Form| Box::pin({
                                    let __owned = form.clone();
                                    async move { (#orig)(&__owned).await }
                                })
                            )
                        })
                        .expect("failed to wrap submit_handler");
                    }
                }
            }

            // Rebuild if no `..rest` is present.
            if es.rest.is_none() {
                let path = &es.path;
                let fields_tokens: Vec<proc_macro2::TokenStream> =
                    es.fields.iter().map(|f| quote! { #f }).collect();
                *e = syn::parse2(
                    quote! { #path { #(#fields_tokens),* , .. ::snow_ui::prelude::default() } },
                )
                .expect("failed to rebuild nested struct with defaults");
            }
        }
        syn::Expr::Array(arr) => {
            for elem in arr.elems.iter_mut() {
                add_defaults_to_expr(elem);
            }
        }
        syn::Expr::Call(call) => {
            for arg in call.args.iter_mut() {
                add_defaults_to_expr(arg);
            }
        }
        syn::Expr::Tuple(t) => {
            for elem in t.elems.iter_mut() {
                add_defaults_to_expr(elem);
            }
        }
        syn::Expr::Paren(p) => add_defaults_to_expr(&mut p.expr),
        syn::Expr::Reference(r) => add_defaults_to_expr(&mut r.expr),
        syn::Expr::Block(b) => {
            for stmt in b.block.stmts.iter_mut() {
                if let syn::Stmt::Expr(expr, _) = stmt {
                    add_defaults_to_expr(expr);
                }
            }
        }
        syn::Expr::Unary(u) => add_defaults_to_expr(&mut u.expr),
        syn::Expr::Binary(b) => {
            add_defaults_to_expr(&mut b.left);
            add_defaults_to_expr(&mut b.right);
        }
        _ => {}
    }
}
