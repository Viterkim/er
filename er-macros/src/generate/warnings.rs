use crate::input::{Field, Input};
use crate::names::plain;
use crate::walk::{Node, Walk, walk_segment, walk_type};
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens as _, quote_spanned};
use syn::{Type, spanned::Spanned as _};

const TREES: [&str; 2] = ["ErTree", "ErSharedTree"];

pub fn warnings(input: &Input<'_>) -> TokenStream {
    if !TREES.iter().any(|name| input.names.contains(*name)) || allows_deprecated(&input.item.attrs)
    {
        return TokenStream::new();
    }

    let mut warnings = TokenStream::new();
    let fields = input
        .cases
        .iter()
        .filter(|case| !allows_deprecated(case.attrs))
        .flat_map(|case| &case.fields);
    for field in fields {
        if !allows_deprecated(&field.item.attrs)
            && holds_tree(&field.item.ty, &input.options.er_path)
        {
            warnings.extend(quote_spanned! {span(field)=>
                const _: () = {
                    #[deprecated(note = "errors go in the tree, not in a field. Put it below your error with `.er()`, use `.er_share()` when several errors need it")]
                    const fn er_tree_in_a_field() {}
                    er_tree_in_a_field()
                };
            });
        }
    }

    warnings
}

fn span(field: &Field<'_>) -> Span {
    match &field.item.ident {
        Some(name) => name.span(),
        None => field.item.ty.span(),
    }
}

pub fn allows_deprecated(attrs: &[syn::Attribute]) -> bool {
    allows(attrs, "deprecated") || allows(attrs, "warnings")
}

pub fn allows(attrs: &[syn::Attribute], lint: &str) -> bool {
    attrs.iter().any(|attr| {
        (attr.path().is_ident("allow") || attr.path().is_ident("expect"))
            && attr
                .meta
                .to_token_stream()
                .into_iter()
                .any(|token| holds_ident(token, lint))
    })
}

fn holds_tree(ty: &syn::Type, er_path: &syn::Path) -> bool {
    let mut stored = StoredTree {
        found: false,
        er_path,
    };
    walk_type(&mut stored, ty);
    stored.found
}

struct StoredTree<'a> {
    found: bool,
    er_path: &'a syn::Path,
}
impl<'a> Walk<'a> for StoredTree<'_> {
    fn enter(&mut self, node: Node<'a>) -> bool {
        match node {
            Node::Type(Type::FnPtr(_)) | Node::Expr(_) => false,
            Node::Type(Type::Path(ty)) => {
                let Some(segment) = ty.path.segments.last() else {
                    return true;
                };
                // Don't flag projections like `<ErTree<E> as Trait<ErTree<E>>>::Item`, only inspect the associated item.
                if ty.qself.is_some() {
                    walk_segment(self, segment);
                    return false;
                }

                let name = plain(&segment.ident);
                if name == "PhantomData" {
                    return false;
                }
                let known_er = ty.path.segments.len() == 1
                    || (ty.path.segments.len() == self.er_path.segments.len() + 1
                        && ty
                            .path
                            .segments
                            .iter()
                            .zip(&self.er_path.segments)
                            .all(|(left, right)| plain(&left.ident) == plain(&right.ident)));
                if known_er && TREES.contains(&name.as_str()) {
                    self.found = true;
                }
                true
            }
            Node::TraitBound(bound) => !bound.path.segments.last().is_some_and(|segment| {
                matches!(plain(&segment.ident).as_str(), "Fn" | "FnMut" | "FnOnce")
            }),
            Node::Type(_)
            | Node::Macro(_)
            | Node::ConstParam(_)
            | Node::Ident(_)
            | Node::Lifetime(_)
            | Node::Tokens(_) => true,
        }
    }
}

fn holds_ident(token: TokenTree, name: &str) -> bool {
    match token {
        TokenTree::Ident(ident) => ident == name,
        TokenTree::Group(group) => group
            .stream()
            .into_iter()
            .any(|token| holds_ident(token, name)),
        _ => false,
    }
}
