use crate::{
    er_add::{Input, expression_span, short_item, split_attributes},
    names::{macro_bindings, shield_bindings},
};
use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};

pub fn expand(
    Input {
        er_path,
        results,
        top,
    }: Input,
) -> TokenStream {
    let bind = macro_bindings(quote!(#top #(#results),*));
    let found = bind("found");
    let errors = bind("err");
    let tree = bind("tree");
    let attempt = bind("attempt");
    let shield = shield_bindings(&[&found, &errors, &tree, &attempt]);

    // Growing on the second failure is slow, and most lists don't get further than a few.
    let reserve = results.len().min(4);
    let attempts = results.iter().map(|result| {
        let (attributes, result) = split_attributes(result);
        let span = expression_span(&result);
        let mut attempt = attempt.clone();
        attempt.set_span(attempt.span().located_at(span));

        // `short_item` is fine with a bare error, but that can never be ok, so it has to be a Result here.
        let push = short_item(&er_path, span, &attempt, &errors, reserve);
        let run = quote_spanned!(span=>
            match #result {
                #attempt => {
                    let _: &::core::result::Result<_, _> = &#attempt;
                    #push
                }
            }
        );

        // Even an empty Option<Rc<_>> makes the future !Send if we keep it across the next await.
        quote! {
            #attributes
            let #found = if let #found @ ::core::option::Option::Some(_) = { #found } {
                #found
            } else {
                #run
            };
        }
    });

    quote! {{
        #shield
        let mut #errors = ::core::default::Default::default();
        let #found = ::core::option::Option::None;
        #(#attempts)*

        match #found {
            ::core::option::Option::Some(#found) if <[#er_path::ErSub]>::is_empty(&#errors) => {
                ::core::result::Result::Ok((#found, ::core::option::Option::None))
            }
            #found => {
                // Drop the temp guards in the top error before `until_ok` prints your errors (Display may need the same lock).
                let #tree = #er_path::er_internal::aggregate::tree_from_branches(
                    #errors,
                    { use #er_path::er_internal::aggregate::ErBatchTop as _; #er_path::er_internal::ErNew(#top).into_batch_top() },
                );
                #er_path::er_internal::aggregate::until_ok(#found, #tree)
            }
        }
    }}
}
