use proc_macro2::{Span, TokenStream, TokenTree};
use quote::quote;
use std::{
    collections::HashSet,
    hash::{DefaultHasher, Hash, Hasher},
};
use syn::Ident;

// A macro inside of your list can use names we never get to see, so ours get a hash on the end.
pub fn macro_bindings(tokens: TokenStream) -> impl Fn(&str) -> Ident {
    let mut hash = DefaultHasher::new();
    tokens.to_string().hash(&mut hash);
    let suffix = hash.finish();
    let reserved = identifiers(tokens);

    move |name| binding(&reserved, &format!("__er_{name}_{suffix:x}"))
}

pub fn plain(ident: &Ident) -> String {
    let mut name = ident.to_string();
    if name.starts_with("r#") {
        name.drain(..2);
    }
    name
}

pub fn identifiers(tokens: TokenStream) -> HashSet<String> {
    let mut names = HashSet::new();
    collect_identifiers(tokens, &mut names);
    names
}

pub fn collect_identifiers(tokens: TokenStream, names: &mut HashSet<String>) {
    let mut pending: Vec<_> = tokens.into_iter().collect();

    while let Some(token) = pending.pop() {
        match token {
            TokenTree::Ident(ident) => {
                names.insert(plain(&ident));
            }
            TokenTree::Group(group) => pending.extend(group.stream()),
            _ => {}
        }
    }
}

pub fn is_reserved_name(name: &str, with_wrap: bool) -> bool {
    let name = name.trim_start_matches("r#");
    name.starts_with('_')
        || matches!(name, "Self" | "Into" | "ErTree" | "ErSharedTree")
        || (with_wrap
            && matches!(
                name,
                "tree" | "error" | "top" | "wrapped" | "title" | "saved" | "writer"
            ))
}

pub fn collect_reserved_identifiers(
    tokens: TokenStream,
    names: &mut HashSet<String>,
    with_wrap: bool,
) {
    let mut pending: Vec<_> = tokens.into_iter().collect();

    while let Some(token) = pending.pop() {
        match token {
            TokenTree::Ident(ident) => {
                let text = plain(&ident);
                if is_reserved_name(&text, with_wrap) {
                    names.insert(text);
                }
            }
            TokenTree::Group(group) => pending.extend(group.stream()),
            _ => {}
        }
    }
}

pub fn is_snake_case(name: &str) -> bool {
    let name = name.trim_start_matches("r#");
    if name.is_ascii() {
        !matches!(name, "self" | "super" | "crate")
            && !name.bytes().any(|byte| byte.is_ascii_uppercase())
    } else {
        snake_case(name) == name
    }
}

pub fn binding(reserved: &HashSet<String>, name: &str) -> Ident {
    if !reserved.contains(name) {
        return Ident::new(name, Span::mixed_site());
    }

    let mut name = name.to_owned();
    while reserved.contains(&name) {
        name.insert(0, '_');
    }
    Ident::new(&name, Span::mixed_site())
}

pub fn shield_bindings<'a>(bindings: impl IntoIterator<Item = &'a Ident>) -> TokenStream {
    let mut bindings = bindings.into_iter();
    let Some(first) = bindings.next() else {
        return TokenStream::new();
    };
    let Some(second) = bindings.next() else {
        return quote!(use ::core::mem::drop as #first;);
    };

    let mut seen = HashSet::new();
    let bindings = [first, second]
        .into_iter()
        .chain(bindings)
        .filter(|binding| seen.insert(plain(binding)));

    // Mixed-site hygiene still resolves constants in patterns. Functions can be shadowed.
    quote! {
        use ::core::mem::{#(drop as #bindings),*};
    }
}

pub fn snake_case(name: &str) -> String {
    let name = name.trim_start_matches("r#");
    let mut chars = name.chars().peekable();
    let mut result = String::with_capacity(name.len());
    let mut previous = '_';

    while let Some(ch) = chars.next() {
        if ch.is_uppercase() && previous != '_' {
            let follows_word = previous.is_lowercase() || previous.is_numeric();
            let ends_acronym = chars.peek().is_some_and(|next| next.is_lowercase());
            if follows_word || ends_acronym {
                result.push('_');
            }
        }
        result.extend(ch.to_lowercase());
        previous = ch;
    }

    if matches!(result.as_str(), "self" | "super" | "crate") {
        result.push('_');
    }
    result
}
