use crate::names::{macro_bindings, shield_bindings};
use proc_macro2::{Delimiter, Group, Span, TokenStream, TokenTree};
use quote::{ToTokens, quote, quote_spanned};
use syn::{LitStr, Path, Token, parse::Parse, parse::ParseStream};

// Reserving up front only pays off in short lists.
pub fn short_list(count: usize) -> bool {
    (2..=4).contains(&count)
}

pub struct Input {
    pub er_path: Path,
    pub results: Vec<TokenTree>,
    pub top: TokenTree,
}
impl Parse for Input {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let er_path = input.parse()?;
        input.parse::<Token![,]>()?;

        let content;
        syn::bracketed!(content in input);
        let results = content.parse_terminated(TokenTree::parse, Token![,])?;
        for result in &results {
            refuse_format(
                &split_attributes(result).1,
                "this doesn't format (report would just say `{..}`). You should use the error as an arg like `er_bail!(SaveErr, error)`. If you want to print the braces, put the text in a `const`",
            )?;
        }

        input.parse::<Token![,]>()?;

        Ok(Self {
            er_path,
            results: results.into_iter().collect(),
            top: input.parse()?,
        })
    }
}

pub fn expand(
    Input {
        er_path,
        results,
        top,
    }: Input,
) -> TokenStream {
    let split: Vec<_> = results.iter().map(split_attributes).collect();
    let bind = macro_bindings(quote!(#top #(#results),*));
    let name = bind("root");
    let rest = bind("rest");
    let pair = split.len() == 2 && split.iter().all(|(attr, _)| attr.is_empty());
    let shield = shield_bindings([&name].into_iter().chain(pair.then_some(&rest)));
    let add = match split.as_slice() {
        [(attributes, only)] if attributes.is_empty() => {
            quote_spanned! {expression_span(only)=>
                (#er_path::er_internal::ErAggregateAdd::add)(
                    0, &mut #name.sub, ::core::iter::once(#only)
                )
            }
        }
        _ if short_list(split.len()) && split.iter().all(|(attr, _)| attr.is_empty()) => {
            let source = bind("input");
            let tag = bind("tag");

            // Moving the list out and back seems stupid but it's faster with two items.
            let sub = pair.then(|| bind("sub"));
            let protect = shield_bindings([&source, &tag].into_iter().chain(&sub));

            let items = split.iter().enumerate().map(|(index, (_, result))| {
                let remaining = split.len() - index;
                let span = expression_span(result);
                let tags = quote_spanned!(span=> 0, 0);
                let add = quote_spanned! {span=>
                    #er_path::er_internal::aggregate::add_list_item
                };
                let push = if let Some(sub) = &sub {
                    quote_spanned! {span=>
                        let mut #sub = #name;
                        (#add)(#tag, &mut #sub, #source, #remaining);
                        #name = #sub;
                    }
                } else {
                    quote_spanned!(span=> (#add)(#tag, &mut #name.sub, #source, #remaining);)
                };

                quote_spanned! {span=>
                    match () {
                        () => {
                            if let ::core::option::Option::Some((#tag, #source)) =
                                (#er_path::er_internal::aggregate::ErListItem::pending)(#tags, #result)
                            {
                                #push
                            }
                        }
                    }
                }
            });

            quote! {{
                #protect
                #(#items)*
            }}
        }
        _ => {
            let items = split.iter().map(|(attributes, result)| {
                let item = item(&er_path, result);
                quote!(#attributes #item)
            });
            quote!(#er_path::er_internal::aggregate::add_branches(&mut #name.sub, &mut [#(#items),*]))
        }
    };

    if pair {
        return quote! {{
            #shield
            let (mut #name, #rest) =
                #er_path::er_internal::ErAddParts::split(#top);
            #add;
            #er_path::er_internal::ErAddRest::join(#rest, #name)
        }};
    }

    quote! {{
        #shield
        let mut #name = #top;
        #add;
        #name
    }}
}

/// Text with a `{name}` in it compiles as a sub error, and then whatever was in `name` is gone.
pub fn refuse_format(item: &TokenTree, message: &str) -> syn::Result<()> {
    let tokens = match item {
        TokenTree::Group(group) if group.delimiter() == Delimiter::None => group.stream(),
        _ => item.clone().into(),
    };

    match syn::parse2::<LitStr>(tokens) {
        Ok(text) if has_placeholder(&text.value()) => Err(syn::Error::new(text.span(), message)),
        Ok(_) | Err(_) => Ok(()),
    }
}

fn has_placeholder(text: &str) -> bool {
    text.replace("{{", "").split('{').skip(1).any(|rest| {
        rest.split_once('}').is_some_and(|(inside, _)| {
            let name = inside.split(':').next().unwrap_or_default();
            // The `{3}` in a regex is fine
            !name.starts_with(|c: char| c.is_ascii_digit())
                && name.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    })
}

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

pub fn short_item(
    er_path: &Path,
    span: Span,
    result: impl ToTokens,
    list: &syn::Ident,
    remaining: usize,
) -> TokenStream {
    quote_spanned! {span=>
        match () {
            () => (#er_path::er_internal::aggregate::push_result)(
                #er_path::er_internal::ErMacroItem(#result, ::core::marker::PhantomData).__er_split(0, 0),
                &mut #list,
                #remaining,
            ),
        }
    }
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
