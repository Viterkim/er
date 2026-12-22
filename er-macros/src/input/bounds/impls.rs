use super::{BoundSyntax, FormatBounds, lifetime_name};
use crate::names::plain;
use crate::walk::{Node, Walk, walk_inside};
use proc_macro2::{TokenStream, TokenTree};
use std::collections::HashSet;
use syn::Type;

impl<'a, 'out> FormatBounds<'a, 'out> {
    pub fn new(
        name: &'a str,
        parameters: &'a HashSet<String>,
        types: &'out mut Vec<&'a Type>,
        keep_type_bound: bool,
    ) -> Self {
        Self {
            name,
            parameters,
            types,
            uses_parameters: false,
            recursive: false,
            keep_type_bound,
        }
    }

    fn enter_type(&mut self, ty: &'a Type) {
        if !self.keep_type_bound
            && let Type::Path(path) = ty
            && path.qself.is_none()
        {
            if is_self_path(&path.path, self.name) {
                self.recursive = true;
                return;
            }

            // Bound what's inside the type like std's derives do, bounding the whole type loops when it's this type.
            if is_qualified_self(&path.path, self.name) {
                self.recursive = true;
                walk_inside(self, ty);
                return;
            }
        }

        let start = self.types.len();

        // Keep projections and their for<'a> whole, the arguments don't say how to format them.
        let keep_type_bound = self.keep_type_bound
            || matches!(ty, Type::FnPtr(_) | Type::Ptr(_) | Type::TraitObject(_))
            || matches!(ty, Type::Path(path) if path.qself.is_some());

        let mut nested = FormatBounds::new(
            self.name,
            self.parameters,
            &mut *self.types,
            keep_type_bound,
        );
        match ty {
            Type::Verbatim(tokens) => nested.uses_parameters = mentions(tokens, self.parameters),
            _ => walk_inside(&mut nested, ty),
        }

        if !nested.recursive {
            // PhantomData<T> can be Debug without T being Debug.
            nested.types.truncate(start);
            if nested.uses_parameters && !self.keep_type_bound {
                nested.types.push(ty);
            }
        }

        self.uses_parameters |= nested.uses_parameters;
        self.recursive |= nested.recursive;
    }
}
impl<'a> Walk<'a> for FormatBounds<'a, '_> {
    fn enter(&mut self, node: Node<'a>) -> bool {
        match node {
            Node::Type(ty) => {
                self.enter_type(ty);
                false
            }
            Node::Ident(ident) => {
                self.uses_parameters |= ident == "Self" || self.parameters.contains(&plain(ident));
                true
            }
            Node::Lifetime(lifetime) => {
                self.uses_parameters |= self.parameters.contains(&lifetime_name(lifetime));
                false
            }
            Node::Macro(mac) => {
                self.uses_parameters |= mentions(&mac.tokens, self.parameters);
                true
            }
            Node::Expr(syn::Expr::Verbatim(tokens)) => {
                self.uses_parameters |= mentions(tokens, self.parameters);
                false
            }
            Node::Expr(_) | Node::TraitBound(_) | Node::ConstParam(_) | Node::Tokens(_) => true,
        }
    }
}

impl<'a> Walk<'a> for BoundSyntax {
    fn enter(&mut self, node: Node<'a>) -> bool {
        self.opaque |= match node {
            Node::Ident(ident) => ident == "$crate",
            Node::Macro(_) | Node::Type(Type::Verbatim(_)) | Node::Expr(syn::Expr::Verbatim(_)) => {
                true
            }
            Node::Type(_)
            | Node::Expr(_)
            | Node::TraitBound(_)
            | Node::ConstParam(_)
            | Node::Lifetime(_)
            | Node::Tokens(_) => false,
        };
        !self.opaque
    }
}

pub fn is_self_path(path: &syn::Path, name: &str) -> bool {
    if path.leading_colon.is_some() {
        return false;
    }

    match path.segments.len() {
        1 => {
            let ident = &path.segments[0].ident;
            ident == "Self" || plain(ident) == name
        }
        2 => path.segments[0].ident == "self" && plain(&path.segments[1].ident) == name,
        _ => false,
    }
}

/// `crate::Name<T>` or `super::Name<T>`, most likely this type spelled from the crate root. A derive can't see
/// which module it's in, so it can also be another module's type with the same name.
pub fn is_qualified_self(path: &syn::Path, name: &str) -> bool {
    let first = &path.segments[0].ident;

    path.leading_colon.is_none()
        && path.segments.len() > 1
        && (first == "crate" || first == "super")
        && path
            .segments
            .last()
            .is_some_and(|segment| plain(&segment.ident) == name)
}

pub fn mentions(tokens: &TokenStream, parameters: &HashSet<String>) -> bool {
    // A lifetime comes through as `'` and then its name, and only counts with the `'` in front.
    let mut lifetime = false;

    tokens.clone().into_iter().any(|token| {
        let quoted = core::mem::take(&mut lifetime);

        match token {
            TokenTree::Ident(ident) if quoted => {
                parameters.contains(&format!("'{}", plain(&ident)))
            }
            TokenTree::Ident(ident) => ident == "Self" || parameters.contains(&plain(&ident)),
            TokenTree::Group(group) => mentions(&group.stream(), parameters),
            TokenTree::Punct(punct) => {
                lifetime = punct.as_char() == '\'';
                false
            }
            TokenTree::Literal(_) => false,
        }
    })
}
