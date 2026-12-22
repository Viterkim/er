use proc_macro2::TokenStream;
use syn::visit::{self, Visit};
use syn::{
    ConstParam, DeriveInput, Expr, Generics, Ident, Lifetime, Macro, PathSegment, TraitBound, Type,
};

pub enum Node<'a> {
    Type(&'a Type),
    Expr(&'a Expr),
    Macro(&'a Macro),
    TraitBound(&'a TraitBound),
    ConstParam(&'a ConstParam),
    Ident(&'a Ident),
    Lifetime(&'a Lifetime),
    Tokens(&'a TokenStream),
}

/// Use this instead of syn's `Visit`, every type that implements that one compiles all 150 of its functions again.
pub trait Walk<'a> {
    /// Return false to skip what's inside.
    fn enter(&mut self, node: Node<'a>) -> bool;
}

pub fn walk_type<'a>(walk: &mut dyn Walk<'a>, ty: &'a Type) {
    Walker(walk).visit_type(ty);
}

/// Like `walk_type`, without entering `ty` itself.
pub fn walk_inside<'a>(walk: &mut dyn Walk<'a>, ty: &'a Type) {
    visit::visit_type(&mut Walker(walk), ty);
}

pub fn walk_segment<'a>(walk: &mut dyn Walk<'a>, segment: &'a PathSegment) {
    visit::visit_path_segment(&mut Walker(walk), segment);
}

pub fn walk_generics<'a>(walk: &mut dyn Walk<'a>, generics: &'a Generics) {
    visit::visit_generics(&mut Walker(walk), generics);
}

pub fn walk_item<'a>(walk: &mut dyn Walk<'a>, item: &'a DeriveInput) {
    visit::visit_derive_input(&mut Walker(walk), item);
}

struct Walker<'w, 'a>(&'w mut dyn Walk<'a>);
impl<'a> Visit<'a> for Walker<'_, 'a> {
    fn visit_type(&mut self, ty: &'a Type) {
        if self.0.enter(Node::Type(ty)) {
            visit::visit_type(self, ty);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if self.0.enter(Node::Expr(expr)) {
            visit::visit_expr(self, expr);
        }
    }

    fn visit_macro(&mut self, mac: &'a Macro) {
        if self.0.enter(Node::Macro(mac)) {
            visit::visit_macro(self, mac);
        }
    }

    fn visit_trait_bound(&mut self, bound: &'a TraitBound) {
        if self.0.enter(Node::TraitBound(bound)) {
            visit::visit_trait_bound(self, bound);
        }
    }

    fn visit_const_param(&mut self, param: &'a ConstParam) {
        if self.0.enter(Node::ConstParam(param)) {
            visit::visit_const_param(self, param);
        }
    }

    fn visit_ident(&mut self, ident: &'a Ident) {
        self.0.enter(Node::Ident(ident));
    }

    fn visit_lifetime(&mut self, lifetime: &'a Lifetime) {
        if self.0.enter(Node::Lifetime(lifetime)) {
            visit::visit_lifetime(self, lifetime);
        }
    }

    fn visit_token_stream(&mut self, tokens: &'a TokenStream) {
        self.0.enter(Node::Tokens(tokens));
    }
}
