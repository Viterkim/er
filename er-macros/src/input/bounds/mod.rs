pub mod impls;

use self::impls::mentions;
use super::{
    Input,
    attrs::FieldMode,
    format::{FormatBody, FormatTrait, Output},
};
use crate::names::plain;
use crate::walk::walk_type;
use quote::ToTokens as _;
use std::collections::HashSet;
use syn::{Generics, Member, Type, WherePredicate, parse_quote};

pub struct FormatBounds<'a, 'out> {
    pub name: &'a str,
    pub parameters: &'a HashSet<String>,
    pub types: &'out mut Vec<&'a Type>,
    pub uses_parameters: bool,
    pub recursive: bool,
    pub keep_type_bound: bool,
}

pub struct BoundSyntax {
    pub opaque: bool,
}

// Identical macro calls and `$crate` paths can resolve to different types at different locations.
pub fn bound_key(ty: &Type) -> Option<String> {
    if let Type::Path(path) = ty
        && path.qself.is_none()
        && path.path.leading_colon.is_none()
        && path.path.segments.len() == 1
        && path.path.segments[0].arguments.is_empty()
    {
        let ident = &path.path.segments[0].ident;
        return (ident != "$crate").then(|| plain(ident));
    }

    let mut syntax = BoundSyntax { opaque: false };
    walk_type(&mut syntax, ty);

    (!syntax.opaque).then(|| ty.to_token_stream().to_string())
}

// Keep `'io` distinct from the module in `io::Error`.
pub fn lifetime_name(lifetime: &syn::Lifetime) -> String {
    format!("'{}", plain(&lifetime.ident))
}

// `&T` prints when `T` does. With both `&'a T: Debug` and `&'b T: Debug` rustc can't pick one and you get E0283.
// Not with one lifetime, somebody can have a `where &'a T: Debug` without a `T: Debug`.
fn behind_references(ty: &Type) -> &Type {
    let mut inner = ty;
    while let Type::Reference(reference) = inner {
        inner = &reference.elem;
    }

    // A `dyn Trait` behind a reference gets its lifetime from it.
    match inner {
        Type::Path(_) => inner,
        _ => ty,
    }
}

pub fn format_generics(input: &Input<'_>, outputs: &[Output]) -> Generics {
    let mut generics = input.item.generics.clone();

    // `&'a str: Debug, &'b str: Debug` looks fine, but rustc can't pick one and gives you E0283. It knows both without
    // us, unless the where clause has something like `&'a str: Parse`.
    let (lifetimes, mut parameters): (HashSet<_>, HashSet<_>) = input
        .parameters
        .iter()
        .cloned()
        .partition(|name| name.starts_with('\''));
    let one_lifetime = lifetimes.len() < 2;
    let bounds_a_borrow = |predicate: &WherePredicate| match predicate {
        WherePredicate::Type(on) => mentions(&on.bounded_ty.to_token_stream(), &lifetimes),
        _ => false,
    };
    if let Some(clause) = &generics.where_clause
        && clause.predicates.iter().any(bounds_a_borrow)
    {
        parameters.extend(lifetimes);
    }

    if parameters.is_empty() {
        return generics;
    }

    let mut seen = Vec::new();
    let mut seen_fields = Vec::new();
    let name = plain(&input.item.ident);

    for case in &input.cases {
        let mut requirements = Vec::new();
        let mut used_default = false;
        for &output in outputs {
            let picked = case.formats.pick(output);
            if let Some(FormatBody::Template(format)) = picked {
                for (argument, requirement) in &format.requirements {
                    let field = &case.fields[argument.field];
                    if let Some(ty) = member_type(&field.item.ty, &argument.members) {
                        requirements.push((field, ty, *requirement));
                    }
                }
            }

            if picked.is_none() && !used_default {
                used_default = true;
                requirements.extend(
                    case.fields
                        .iter()
                        .filter(|field| field.printed_by_default())
                        .map(|field| (field, &field.item.ty, FormatTrait::Debug)),
                );
            }
        }

        for (field, ty, format) in requirements {
            if field.options.mode != FieldMode::Normal {
                continue;
            }

            let field = (ty as *const Type, format);
            if seen_fields.contains(&field) {
                continue;
            }
            seen_fields.push(field);

            let mut types = Vec::new();
            let mut bounds = FormatBounds::new(&name, &parameters, &mut types, false);
            walk_type(&mut bounds, ty);

            // A Display template like `{children:?}` needs the bounds from Self's Debug impl too.
            if bounds.recursive
                && matches!(
                    (outputs, format),
                    ([Output::Display, Output::DisplayAlt], FormatTrait::Debug)
                        | ([Output::Debug], FormatTrait::Display)
                )
            {
                return format_generics(
                    input,
                    &[Output::Display, Output::DisplayAlt, Output::Debug],
                );
            }

            for ty in types {
                let ty = if one_lifetime || format == FormatTrait::Pointer {
                    ty
                } else {
                    behind_references(ty)
                };
                if let Some(key) = bound_key(ty) {
                    let key = (key, format);
                    if seen.contains(&key) {
                        continue;
                    }
                    seen.push(key);
                }

                let format = format.ident();
                let predicate = parse_quote!(#ty: ::core::fmt::#format);
                generics.make_where_clause().predicates.push(predicate);
            }
        }
    }

    generics
}

// Named types hide their field types from the derive. Rust checks those accesses.
pub fn member_type<'a>(mut ty: &'a Type, members: &[Member]) -> Option<&'a Type> {
    for member in members {
        loop {
            ty = match ty {
                Type::Reference(reference) => &reference.elem,
                Type::Paren(paren) => &paren.elem,
                Type::Group(group) => &group.elem,
                _ => break,
            };
        }

        let (Type::Tuple(tuple), Member::Unnamed(index)) = (ty, member) else {
            return None;
        };
        ty = tuple.elems.iter().nth(index.index as usize)?;
    }

    Some(ty)
}
