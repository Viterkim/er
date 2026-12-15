use crate::{
    er_add::{self, Input, expression_span},
    names::{macro_bindings, shield_bindings},
};
use proc_macro2::{TokenStream, TokenTree};
use quote::{format_ident, quote, quote_spanned};
use syn::{Attribute, parse::Parser};

fn cfg_attribute(result: &TokenTree) -> Option<Attribute> {
    let (attributes, _) = er_add::split_attributes(result);
    Attribute::parse_outer
        .parse2(attributes)
        .ok()?
        .into_iter()
        .find(|attr| attr.path().is_ident("cfg"))
}

pub fn expand(
    Input {
        er_path,
        results,
        top,
    }: Input,
) -> syn::Result<TokenStream> {
    if let Some(cfg) = results.iter().find_map(cfg_attribute) {
        return Err(syn::Error::new_spanned(
            cfg,
            "`er_all!` gives you a tuple of the values, so an item can't be cfg'd out. Put the `#[cfg]` on the whole `er_all!` call",
        ));
    }

    let bind = macro_bindings(quote!(#top #(#results),*));
    let ok = bind("ok");
    let errors = bind("err");
    let shield = shield_bindings([&ok, &errors]);

    if er_add::short_list(results.len()) {
        let helper = format_ident!("all_values_{}", results.len());
        let items = results.iter().enumerate().map(|(index, result)| {
            let span = expression_span(result);
            er_add::short_item(&er_path, span, result, &errors, results.len() - index)
        });

        return Ok(quote! {{
            use #er_path::er_internal::ErWrappedFallback as _;

            #shield
            let mut #errors = ::core::default::Default::default();
            match #er_path::er_internal::aggregate::#helper(#(#items),*) {
                ::core::option::Option::Some(#ok) => ::core::result::Result::Ok(#ok),
                ::core::option::Option::None => ::core::result::Result::Err(
                    #er_path::er_internal::aggregate::tree_from_branches(
                        #errors,
                        #er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top),
                    ),
                ),
            }
        }});
    }

    let items = results.iter().map(|result| {
        let span = expression_span(result);

        // The match arm drops each item's temps before the next one runs, so two `borrow_mut()` don't panic.
        quote_spanned!(span=>
            match () {
                () => #er_path::er_internal::ErMacroItem(#result, ::core::marker::PhantomData).item(0),
            }
        )
    });
    let gathered = if results.len() <= 12 {
        let helper = format_ident!("all_results_{}", results.len());
        quote!(#er_path::er_internal::aggregate::#helper(#(#items),*))
    } else {
        let values: Vec<_> = (0..results.len())
            .map(|index| format_ident!("__er_value_{index}"))
            .collect();
        let shields = shield_bindings(&values);
        let types = values
            .iter()
            .map(|_| quote!(::core::result::Result<_, #er_path::ErBranch>));

        quote! {
            ({
                #shields
                |(#(#values,)*): (#(#types,)*)| match (#(#values,)*) {
                    (#(::core::result::Result::Ok(#values),)*) =>
                        ::core::result::Result::Ok((#(#values,)*)),
                    (#(#values,)*) => ::core::result::Result::Err(
                        #er_path::er_internal::aggregate::gather_branches(
                            &mut [#(#values.map(::core::mem::drop)),*],
                        ),
                    ),
                }
            })((#(#items,)*))
        }
    };

    Ok(quote! {{
        use #er_path::er_internal::ErWrappedFallback as _;

        #shield
        match #gathered {
            ::core::result::Result::Ok(#ok) => ::core::result::Result::Ok(#ok),
            ::core::result::Result::Err(#errors) => ::core::result::Result::Err(
                #er_path::er_internal::aggregate::tree_from_branches(
                    #errors,
                    #er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top),
                ),
            ),
        }
    }})
}
