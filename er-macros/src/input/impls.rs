use super::{
    Case, Constructors, Field, IdentifierNames, Input, ValueNames, attrs,
    attrs::FieldMode,
    bounds::lifetime_name,
    format::{FormatBody, Formats},
};
use crate::fields::option_inner;
use crate::names::{collect_reserved_identifiers, is_reserved_name, is_snake_case, plain};
use crate::walk::{Node, Walk, walk_generics, walk_item, walk_type};
use proc_macro2::TokenTree;
use std::collections::HashSet;
use syn::{Data, DeriveInput, Expr, Fields, Ident, Type, Variant};

impl Field<'_> {
    pub fn printed_by_default(&self) -> bool {
        match self.options.mode {
            FieldMode::Skip => false,
            FieldMode::Normal | FieldMode::Censor => self
                .options
                .source
                .is_none_or(|source| source.show_in_parent),
        }
    }
}

impl Constructors {
    fn check_field(self, field: &syn::Field, options: &attrs::FieldOptions) -> syn::Result<()> {
        let option = if options.default.is_some() {
            "default"
        } else if options.src_location {
            "src_location"
        } else {
            return Ok(());
        };

        let reason = match self {
            Self::TypeVisibility => return Ok(()),
            Self::Disabled => "`#[er(no_new)]` turns off the constructor",
            Self::NonExhaustive => "er skips the constructor on this `#[non_exhaustive]` item",
        };
        Err(syn::Error::new_spanned(
            field,
            format!("`#[er({option})]` needs a generated constructor, but {reason}"),
        ))
    }
}

impl<'a> Case<'a> {
    fn parse(
        item: &'a DeriveInput,
        variant: Option<&'a Variant>,
        shape: &'a Fields,
        format: &attrs::FormatOptions,
        type_names: &HashSet<String>,
        no_new: bool,
        default_variant: bool,
    ) -> syn::Result<Self> {
        let (variant_ident, attrs) = match variant {
            Some(variant) => (Some(&variant.ident), variant.attrs.as_slice()),
            None => (None, item.attrs.as_slice()),
        };
        let constructors = if no_new {
            Constructors::Disabled
        } else if attrs.iter().any(|attr| {
            attr.path()
                .get_ident()
                .is_some_and(|ident| plain(ident) == "non_exhaustive")
        }) {
            Constructors::NonExhaustive
        } else {
            Constructors::TypeVisibility
        };

        if default_variant {
            let reason = match constructors {
                Constructors::TypeVisibility => None,
                Constructors::Disabled => Some("`#[er(no_new)]` turns off the constructor"),
                Constructors::NonExhaustive => {
                    Some("er skips the constructor on this `#[non_exhaustive]` variant")
                }
            };
            if let Some(reason) = reason {
                return Err(syn::Error::new_spanned(
                    variant,
                    format!(
                        "`#[er(default)]` on a variant needs a generated constructor, but {reason}"
                    ),
                ));
            }
        }

        let mut fields = Vec::with_capacity(shape.len());
        for item in shape {
            let mut options = attrs::field(&item.attrs)?;
            constructors.check_field(item, &options)?;
            options.exact |= exact_type(&item.ty, type_names);
            options.takes_inner = !options.exact
                && option_inner(&item.ty).is_some_and(|inner| !exact_type(inner, type_names));

            if options.source.is_some() && options.mode == FieldMode::Censor {
                return Err(syn::Error::new_spanned(
                    item,
                    "pick `source` or `fmt_censor`, a source gets printed by every reporter so it can't stay hidden",
                ));
            }
            if options.source.is_some()
                && fields
                    .iter()
                    .any(|field: &Field<'_>| field.options.source.is_some())
            {
                return Err(syn::Error::new_spanned(
                    item,
                    "only one field can be `source`, pick a favorite and take `source` off the rest",
                ));
            }
            fields.push(Field {
                item,
                options,
                used_in_format: false,
            });
        }

        // Defaults only at the end, otherwise removing one would silently shift the next field into its place.
        let mut arguments = fields.iter().filter(|field| !field.options.src_location);
        if (variant_ident.is_none() || default_variant)
            && arguments.any(|field| field.options.default.is_some())
            && let Some(field) = arguments.find(|field| field.options.default.is_none())
        {
            return Err(syn::Error::new_spanned(
                field.item,
                "the `#[er(default)]` fields go last, move this one above them",
            ));
        }

        if variant_ident.is_some()
            && !default_variant
            && let Some(field) = fields.iter().find(|field| field.options.default.is_some())
        {
            return Err(syn::Error::new_spanned(
                field.item,
                "`default` only works on struct fields or a `#[er(default)]` enum variant",
            ));
        }

        let formats = Formats::parse(format, &fields, variant_ident)?;
        if variant_ident.is_some() {
            let mut use_default = false;
            for &output in formats.outputs() {
                match formats.pick(output) {
                    Some(FormatBody::Template(format)) => {
                        for (argument, _) in &format.arguments {
                            fields[argument.field].used_in_format = true;
                        }
                    }
                    Some(FormatBody::Function(_)) => (),
                    None => use_default = true,
                }
            }

            if use_default {
                for field in &mut fields {
                    field.used_in_format |= field.printed_by_default();
                }
            }
        }

        Ok(Self {
            variant: variant_ident,
            attrs,
            shape,
            fields,
            formats,
            constructors,
            default_variant,
        })
    }
}

impl<'a> Input<'a> {
    pub fn parse(item: &'a DeriveInput) -> syn::Result<Self> {
        let options = attrs::container(&item.attrs)?;
        if let Some(wrap) = &options.wrap
            && let Some(name) = &wrap.name
            && plain(name) == plain(&item.ident)
        {
            return Err(syn::Error::new_spanned(
                name,
                "the Wrap can't share a name with your error, pick another `name` or leave it out to get `MyErrWrap`",
            ));
        }

        let type_names: HashSet<_> = item
            .generics
            .type_params()
            .map(|param| plain(&param.ident))
            .collect();

        let cases = match &item.data {
            Data::Struct(data) => vec![Case::parse(
                item,
                None,
                &data.fields,
                &options.format,
                &type_names,
                options.no_new,
                false,
            )?],
            Data::Enum(data) => {
                if let Some(attrs::FormatValue::Literal(literal)) = &options.format.shared {
                    return Err(syn::Error::new_spanned(
                        literal,
                        "put the format string on each variant that needs it, or use a function like `#[er(fmt = Self::describe)]` on the enum",
                    ));
                }

                let mut cases = Vec::with_capacity(data.variants.len());
                let mut has_default = false;
                for variant in &data.variants {
                    let attrs::VariantOptions {
                        mut format,
                        no_new: skip_constructors,
                        default: default_variant,
                    } = attrs::variant(&variant.attrs)?;
                    if default_variant {
                        if has_default {
                            return Err(syn::Error::new_spanned(
                                variant,
                                "only one variant can be `default`, pick one and take `default` off the rest",
                            ));
                        }
                        has_default = true;
                    }
                    if format.shared.is_none() {
                        format.display = format.display.or_else(|| options.format.display.clone());
                        format.debug = format.debug.or_else(|| options.format.debug.clone());
                        format.shared = options.format.shared.clone();
                    }
                    format.display_alt = format
                        .display_alt
                        .or_else(|| options.format.display_alt.clone());

                    let case = Case::parse(
                        item,
                        Some(variant),
                        &variant.fields,
                        &format,
                        &type_names,
                        options.no_new || skip_constructors,
                        default_variant,
                    )?;
                    cases.push(case);
                }

                cases
            }
            Data::Union(data) => {
                return Err(syn::Error::new_spanned(
                    data.union_token,
                    "`#[derive(Er)]` works on structs and enums, unions are on their own",
                ));
            }
        };

        let mut parameters = type_names;
        parameters.extend(
            item.generics
                .const_params()
                .map(|param| plain(&param.ident)),
        );
        parameters.extend(
            item.generics
                .lifetimes()
                .map(|param| lifetime_name(&param.lifetime)),
        );

        if let Some(wrap) = &options.wrap {
            let source = cases
                .iter()
                .flat_map(|case| &case.fields)
                .find(|field| field.options.source.is_some());
            if wrap.std_error
                && let Some(field) = source
            {
                return Err(syn::Error::new_spanned(
                    field.item,
                    "drop this field and put the error below with `.er(..)`, a `std_error` Wrap's `source()` is what's below it and `.er_find()` can't see this one",
                ));
            }

            let name = match &wrap.name {
                Some(name) => plain(name),
                None => format!("{}Wrap", plain(&item.ident)),
            };

            let parameter = item
                .generics
                .params
                .iter()
                .filter_map(|parameter| match parameter {
                    syn::GenericParam::Type(parameter) => Some(("type", &parameter.ident)),
                    syn::GenericParam::Const(parameter) => Some(("const", &parameter.ident)),
                    syn::GenericParam::Lifetime(_) => None,
                })
                .find(|(_, parameter)| plain(parameter) == name);
            if let Some((kind, parameter)) = parameter {
                let ident = match &wrap.name {
                    Some(ident) => ident,
                    None => parameter,
                };

                return Err(syn::Error::new_spanned(
                    ident,
                    format!(
                        "the Wrap would be called `{name}`, which is already a {kind} parameter here, \
                         pick another with `wrap(name = ...)`"
                    ),
                ));
            }
        }

        let mut names = IdentifierNames {
            names: HashSet::new(),
            with_wrap: options.wrap.is_some(),
        };
        walk_item(&mut names, item);

        // Only the field types share a scope with the constructor arguments, defaults and format fns don't.
        let mut scope_names = ValueNames::default();
        let needs_scope_names = !options.no_new
            && cases.iter().any(|case| {
                !matches!(
                    case.constructors,
                    Constructors::Disabled | Constructors::NonExhaustive
                ) && !case.fields.is_empty()
            });
        if needs_scope_names {
            walk_generics(&mut scope_names, &item.generics);
            for field in cases.iter().flat_map(|case| &case.fields) {
                walk_type(&mut scope_names, &field.item.ty);
            }
        }

        Ok(Self {
            item,
            options,
            cases,
            parameters,
            names: names.names,
            scope_names,
        })
    }
}

impl<'a> Walk<'a> for IdentifierNames {
    fn enter(&mut self, node: Node<'a>) -> bool {
        match node {
            Node::Ident(ident) => {
                let text = plain(ident);
                if is_reserved_name(&text, self.with_wrap) {
                    self.names.insert(text);
                }
            }
            Node::Tokens(tokens) => {
                collect_reserved_identifiers(tokens.clone(), &mut self.names, self.with_wrap);
            }
            Node::Type(_)
            | Node::Expr(_)
            | Node::Macro(_)
            | Node::TraitBound(_)
            | Node::ConstParam(_)
            | Node::Lifetime(_) => {}
        }
        true
    }
}

impl ValueNames {
    fn record(&mut self, ident: &Ident) {
        let text = plain(ident);
        if is_snake_case(&text) {
            self.names.insert(text);
        }
    }
}
impl<'a> Walk<'a> for ValueNames {
    fn enter(&mut self, node: Node<'a>) -> bool {
        match node {
            Node::Macro(_) => {
                self.opaque = true;
                return false;
            }
            // A path in a generic argument parses as a type, `Buf<SIZE>` could be a const all the same.
            Node::Type(Type::Path(path)) if path.qself.is_none() => {
                if let Some(ident) = path.path.get_ident() {
                    self.record(ident);
                }
            }
            Node::Expr(Expr::Path(path)) => {
                if let Some(ident) = path.path.get_ident() {
                    self.record(ident);
                }
            }
            Node::ConstParam(param) => self.record(&param.ident),
            Node::Tokens(tokens) => {
                let mut pending: Vec<_> = tokens.clone().into_iter().collect();

                while let Some(token) = pending.pop() {
                    match token {
                        TokenTree::Ident(ident) => self.record(&ident),
                        TokenTree::Group(group) => pending.extend(group.stream()),
                        _ => {}
                    }
                }
            }
            Node::Type(_)
            | Node::Expr(_)
            | Node::TraitBound(_)
            | Node::Ident(_)
            | Node::Lifetime(_) => {}
        }
        true
    }
}

pub fn exact_type(ty: &Type, type_names: &HashSet<String>) -> bool {
    let path = match ty {
        Type::Paren(ty) => return exact_type(&ty.elem, type_names),
        Type::Group(ty) => return exact_type(&ty.elem, type_names),
        Type::FnPtr(_)
        | Type::Reference(_)
        | Type::Ptr(_)
        | Type::Tuple(_)
        | Type::Array(_)
        | Type::Slice(_) => return true,
        Type::Path(path) if path.qself.is_none() => &path.path,
        _ => return false,
    };

    let segments = &path.segments;
    let primitive_path = segments.len() == 3
        && matches!(plain(&segments[0].ident).as_str(), "core" | "std")
        && plain(&segments[1].ident) == "primitive";
    if segments.len() != 1 && !primitive_path {
        return false;
    }

    let Some(segment) = segments.last() else {
        return false;
    };
    let name = plain(&segment.ident);
    if path.get_ident().is_some() && type_names.contains(&name) {
        return true;
    }

    matches!(
        name.as_str(),
        "bool"
            | "char"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f32"
            | "f64"
    )
}
