use crate::names::{binding, binding_suffix, identifiers, shield_bindings};
use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use syn::{Path, Token, parse::Parse, parse::ParseStream};

// Reserving up front only pays off in short lists.
pub fn short_list(count: usize) -> bool {
    (2..=4).contains(&count)
}

pub enum Input {
    Add(TokenStream),
    Batch {
        er_path: Path,
        collected: BatchItems,
        top: TokenTree,
    },
}

pub enum BatchItems {
    /// Each item's attributes, like `#[cfg(..)]`, and the item.
    List(Vec<(TokenStream, TokenTree)>),
    Gathered(TokenTree),
}

impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let er_path: Path = input.parse()?;
        input.parse::<Token![,]>()?;
        let collected = if input.peek(syn::token::Bracket) {
            let content;
            syn::bracketed!(content in input);
            let results = content.parse_terminated(TokenTree::parse, Token![,])?;
            let split: Vec<_> = results.iter().map(split_attributes).collect();
            if input.peek(Token![;]) {
                input.parse::<Token![;]>()?;
                let top: TokenTree = input.parse()?;
                let tokens = quote!(#top #results);
                let reserved = identifiers(tokens.clone());
                let name = binding(&reserved, "__er_root");
                let shield = shield_bindings([&name]);
                let add = match split.as_slice() {
                    [(attributes, only)] if attributes.is_empty() => {
                        quote_spanned! {expression_span(only)=>
                            (#er_path::er_internal::ErAggregateAdd::add)(
                                0, &mut #name.sub, ::core::iter::once(#only)
                            )
                        }
                    }
                    _ if short_list(split.len())
                        && split.iter().all(|(attr, _)| attr.is_empty()) =>
                    {
                        let suffix = binding_suffix(&tokens);
                        let source = binding(&reserved, &format!("__er_input_{suffix:x}"));
                        let tag = binding(&reserved, &format!("__er_tag_{suffix:x}"));
                        let sub = binding(&reserved, &format!("__er_sub_{suffix:x}"));
                        let protect = shield_bindings([&source, &tag, &sub]);
                        let tags = quote!(0, 0);
                        let items = split.iter().enumerate().map(|(index, (_, result))| {
                            let remaining = split.len() - index;
                            quote_spanned! {expression_span(result)=>
                                match () {
                                    () => {
                                        #protect
                                        if let ::core::option::Option::Some((#tag, #source)) =
                                            (#er_path::er_internal::aggregate::ErListItem::pending)(#tags, #result)
                                        {
                                            let mut #sub = #name.sub;
                                            (#er_path::er_internal::aggregate::add_list_item)(
                                                #tag, &mut #sub, #source, #remaining,
                                            );
                                            #name.sub = #sub;
                                        }
                                    }
                                }
                            }
                        });

                        quote!(#(#items)*)
                    }
                    _ => {
                        // Attributes go on the array slot, so a `#[cfg(..)]` that's off takes the whole item out.
                        let items = split.iter().map(|(attributes, result)| {
                            let item = item(&er_path, result);
                            quote!(#attributes #item)
                        });
                        quote!(#er_path::er_internal::aggregate::add_branches(&mut #name.sub, &mut [#(#items),*]))
                    }
                };

                return Ok(Self::Add(quote! {{
                    #shield
                    let mut #name = #er_path::__er_add_root!(#top);
                    #add;
                    #name
                }}));
            }

            BatchItems::List(split)
        } else {
            let expr: TokenTree = input.parse()?;
            BatchItems::Gathered(expr)
        };

        input.parse::<Token![,]>()?;
        Ok(Self::Batch {
            er_path,
            collected,
            top: input.parse()?,
        })
    }
}

// A list item is an `expr` from macro_rules, which arrives as a group without delimiters. Its outer attributes
// come first in that group.
pub fn split_attributes(result: &TokenTree) -> (TokenStream, TokenTree) {
    let no_attributes = || (TokenStream::new(), result.clone());
    let TokenTree::Group(group) = result else {
        return no_attributes();
    };
    if group.delimiter() != Delimiter::None {
        return no_attributes();
    }

    let mut tokens: Vec<TokenTree> = group.stream().into_iter().collect();
    let mut attributes = TokenStream::new();
    let mut taken = 0;
    while let [TokenTree::Punct(pound), TokenTree::Group(body), ..] = &tokens[taken..] {
        if pound.as_char() != '#' || body.delimiter() != Delimiter::Bracket {
            break;
        }

        attributes.extend([tokens[taken].clone(), tokens[taken + 1].clone()]);
        taken += 2;
    }
    if taken == 0 {
        return no_attributes();
    }

    let mut rest = Group::new(Delimiter::None, tokens.drain(taken..).collect());
    rest.set_span(group.span());
    (attributes, TokenTree::Group(rest))
}

// The match arm drops its temporaries, so one item's lock guard is gone before the next runs.
fn item(er_path: &Path, result: &TokenTree) -> TokenStream {
    quote_spanned!(expression_span(result)=>
        match () {
            () => <_ as #er_path::er_internal::ErAggregateItem<_, _>>::item(0, #result)
                .map(::core::mem::drop),
        }
    )
}

// Append inside the arm too, a lock error's guard has to drop before the next item.
pub fn short_item(
    er_path: &Path,
    result: &TokenTree,
    list: &syn::Ident,
    remaining: usize,
) -> TokenStream {
    let source = binding(&identifiers(quote!(#result)), &format!("{list}_input"));
    let shield = shield_bindings([&source]);
    let tags = quote!(0, 0);
    let span = expression_span(result);

    quote_spanned! {span=>
        match () {
            () => {
                #shield
                match #er_path::er_internal::ErMacroItem(#result, ::core::marker::PhantomData).__er_split(#tags) {
                    ::core::result::Result::Ok(#source) => ::core::option::Option::Some(#source),
                    ::core::result::Result::Err(#source) => {
                        #list = ::core::option::Option::Some(
                            (#er_path::er_internal::aggregate::add_failure)(#list, #remaining, #source)
                        );
                        ::core::option::Option::None
                    }
                }
            }
        }
    }
}

pub fn expand(input: Input) -> TokenStream {
    let (er_path, collected, top) = match input {
        Input::Add(tree) => return tree,
        Input::Batch {
            er_path,
            collected,
            top,
        } => (er_path, collected, top),
    };
    let top = quote!(#er_path::er_internal::aggregate::ErBatchTop::into_batch_top(#top));

    match collected {
        BatchItems::List(items)
            if short_list(items.len()) && items.iter().all(|(attr, _)| attr.is_empty()) =>
        {
            let inputs = items.iter().map(|(_, item)| item);
            let tokens = quote!(#top #(#inputs)*);
            let suffix = binding_suffix(&tokens);
            let name = binding(&identifiers(tokens), &format!("__er_batch_{suffix:x}"));
            let shield = shield_bindings([&name]);
            let items = items
                .iter()
                .enumerate()
                .map(|(i, (_, input))| short_item(&er_path, input, &name, items.len() - i));

            quote! {{
                use #er_path::er_internal::ErWrappedFallback as _;

                #shield
                let mut #name = ::core::option::Option::None;
                #(let _ = #items;)*

                match #name {
                    ::core::option::Option::None => ::core::result::Result::Ok(()),
                    ::core::option::Option::Some(#name) => ::core::result::Result::Err(
                        #er_path::er_internal::aggregate::tree_from_branches(#name, #top)
                    ),
                }
            }}
        }
        BatchItems::List(items) if items.iter().any(|(attributes, _)| !attributes.is_empty()) => {
            // Like an array, a `#[cfg(..)]` that's off takes the item out.
            let items = items.iter().map(|(attributes, result)| {
                let item = item(&er_path, result);
                quote!(#attributes #item)
            });
            let collected =
                quote!(#er_path::er_internal::aggregate::gather_branches(&mut [#(#items),*]));
            gathered(&er_path, collected, &top)
        }
        BatchItems::List(items) => {
            let items: Vec<_> = items
                .iter()
                .map(|(_, result)| item(&er_path, result))
                .collect();
            let reserved = identifiers(quote!(#top #(#items)*));
            let names: Vec<_> = (0..items.len())
                .map(|index| binding(&reserved, &format!("__er_item_{index}")))
                .collect();
            let shield = shield_bindings(&names);

            quote! {{
                #shield
                #(let #names = #items;)*
                if true #(&& ::core::result::Result::is_ok(&#names))* {
                    ::core::result::Result::Ok(())
                } else {
                    ::core::result::Result::Err(
                        #er_path::er_internal::aggregate::tree_from_branches(
                            #er_path::er_internal::aggregate::gather_branches(&mut [#(#names),*]),
                            #top,
                        ),
                    )
                }
            }}
        }
        BatchItems::Gathered(collected) => gathered(&er_path, quote!(#collected), &top),
    }
}

fn gathered(er_path: &Path, collected: TokenStream, top: &TokenStream) -> TokenStream {
    let errors = binding(&identifiers(quote!(#top #collected)), "__er_batch");
    let shield = shield_bindings([&errors]);

    // Called by path, so a caller's trait with its own `is_empty()` can't change what this checks.
    quote! {{
        #shield
        let #errors = #collected;
        if <[#er_path::ErSub]>::is_empty(&#errors) {
            ::core::result::Result::Ok(())
        } else {
            ::core::result::Result::Err(#er_path::er_internal::aggregate::tree_from_branches(#errors, #top))
        }
    }}
}

pub fn expression_span(result: &TokenTree) -> Span {
    match result {
        TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
            // macro_rules! gives us a group whose span points at the macro invocation.
            group
                .stream()
                .into_iter()
                .next()
                .map_or(group.span(), |first| expression_span(&first))
        }
        _ => result.span(),
    }
}
