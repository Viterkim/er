use crate::names::plain;
use proc_macro2::{Span, TokenStream, TokenTree};
use syn::parse::{ParseStream, discouraged::Speculative as _};
use syn::{Attribute, Error, Expr, ExprPath, Ident, LitStr, Meta, Path, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldMode {
    Normal,
    Skip,
    Censor,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceMode {
    Normal,
    Deref,
}

#[derive(Clone, Copy)]
pub struct SourceOptions {
    pub mode: SourceMode,
    pub show_in_parent: bool,
}

pub enum FieldDefault {
    Trait,
    Expression(Expr),
}

pub struct FieldOptions {
    pub mode: FieldMode,
    pub exact: bool,
    pub takes_inner: bool,
    pub source: Option<SourceOptions>,
    pub default: Option<FieldDefault>,
    pub src_location: bool,
}

#[derive(Clone)]
pub enum FormatValue {
    Literal(LitStr),
    Function(ExprPath),
}

#[derive(Clone, Default)]
pub struct FormatOptions {
    pub shared: Option<FormatValue>,
    pub display: Option<FormatValue>,
    pub display_alt: Option<FormatValue>,
    pub debug: Option<FormatValue>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WrapOutput {
    Top,
    Report,
}

#[derive(Default)]
pub struct WrapOptions {
    pub name: Option<Ident>,
    pub output: Option<WrapOutput>,
    pub std_error: bool,
}

pub struct ContainerOptions {
    pub er_path: Path,
    pub wrap: Option<WrapOptions>,
    pub format: FormatOptions,
    pub no_new: bool,
}

pub fn er_attributes(attributes: &[Attribute]) -> impl Iterator<Item = &Attribute> {
    attributes.iter().filter(|attribute| {
        attribute
            .path()
            .get_ident()
            .is_some_and(|ident| plain(ident) == "er")
    })
}

pub fn require_list(attribute: &Attribute, expected: &str) -> Result<()> {
    match &attribute.meta {
        Meta::List(list) if list.tokens.is_empty() => Err(Error::new_spanned(
            attribute,
            format!("`#[er()]` is empty, {expected}"),
        )),
        Meta::List(list) => {
            if matches!(
                list.tokens.clone().into_iter().next(),
                Some(TokenTree::Literal(_))
            ) && let Ok(text) = list.parse_args::<LitStr>()
            {
                return Err(Error::new_spanned(
                    &text,
                    format!(
                        "use `#[er(fmt = {:?})]` on the struct or variant",
                        text.value()
                    ),
                ));
            }
            Ok(())
        }
        _ => Err(Error::new_spanned(attribute, expected.to_string())),
    }
}

fn no_new(meta: &syn::meta::ParseNestedMeta<'_>, set: &mut bool) -> Result<()> {
    if *set {
        return Err(meta.error("you already set `no_new`, drop the duplicate"));
    }
    if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
        return Err(meta.error("just write `#[er(no_new)]`, without a value"));
    }

    *set = true;
    Ok(())
}

pub fn container(attributes: &[Attribute]) -> Result<ContainerOptions> {
    const EXPECTED: &str = "on the type you can use `fmt`, `fmt_display`, `fmt_display_alt`, `fmt_debug`, `crate = ...`, `no_new` or `wrap` (`Er` only)";

    let mut er_path = None;
    let mut wrap_options = None;
    let mut formats = FormatOptions::default();
    let mut skip_constructors = false;

    for attribute in er_attributes(attributes) {
        require_list(attribute, EXPECTED)?;

        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("no_new") {
                return no_new(&meta, &mut skip_constructors);
            }

            if meta.path.is_ident("fmt")
                || meta.path.is_ident("fmt_display")
                || meta.path.is_ident("fmt_display_alt")
                || meta.path.is_ident("fmt_debug")
            {
                format(&meta, &mut formats)?;
                return Ok(());
            }

            if meta.path.is_ident("crate") {
                if er_path.is_some() {
                    return Err(meta.error("you already set `crate`, drop the duplicate"));
                }
                let value = meta.value()?;
                if value.peek(LitStr) {
                    return Err(value.error("use the crate path without quotes, like `crate = er`"));
                }
                er_path = Some(value.parse()?);
                return Ok(());
            }

            if meta.path.is_ident("wrap") {
                if wrap_options.is_some() {
                    return Err(meta.error("you already set `wrap`, drop the duplicate"));
                }
                wrap_options = Some(wrap(&meta)?);
                return Ok(());
            }

            if meta.path.is_ident("default") {
                return Err(meta.error("`default` goes on a field or an enum variant, not on the type"));
            }

            if meta.path.is_ident("src_location") {
                return Err(meta.error("`src_location` goes on a field, not on the type"));
            }

            if meta.path.is_ident("show_in_parent") {
                return Err(meta.error("`show_in_parent` goes on the `#[er(source)]` field"));
            }

            if meta.path.is_ident("fmt_skip")
                || meta.path.is_ident("fmt_censor")
                || meta.path.is_ident("exact")
                || meta.path.is_ident("source")
            {
                return Err(meta.error("`fmt_skip`, `fmt_censor`, `exact` and `source` go on a field, not on the type"));
            }

            if meta.path.is_ident("into_report_string") {
                return Err(meta.error("`into_report_string` is gone, hand the report out next to your error with `.er_split()`, `Result<T, (MyError, String)>`"));
            }

            Err(meta.error(EXPECTED))
        })?;
    }

    let er_path = er_path.unwrap_or_else(|| {
        let mut path = Path::from(Ident::new("er", Span::call_site()));
        path.leading_colon = Some(Default::default());
        path
    });

    Ok(ContainerOptions {
        er_path,
        wrap: wrap_options,
        format: formats,
        no_new: skip_constructors,
    })
}

pub fn wrap(meta: &syn::meta::ParseNestedMeta<'_>) -> Result<WrapOptions> {
    let mut options = WrapOptions::default();

    if meta.input.peek(syn::token::Eq) {
        return Err(meta.error(
            "`wrap` didn't like that, try `wrap`, `wrap(name = MyName)` or `wrap(output = report)`",
        ));
    }

    if !meta.input.peek(syn::token::Paren) {
        return Ok(options);
    }

    meta.parse_nested_meta(|inner| {
        if inner.path.is_ident("name") {
            if options.name.is_some() {
                return Err(inner.error("you already set `name`, drop the duplicate"));
            }
            let value = inner.value()?;
            if value.peek(LitStr) {
                return Err(
                    value.error("use a name without quotes, like `wrap(name = HandlerError)`")
                );
            }
            options.name = Some(value.parse()?);
            return Ok(());
        }

        if inner.path.is_ident("output") {
            if options.output.is_some() {
                return Err(inner.error("you already set `output`, drop the duplicate"));
            }

            let value = inner.value()?;
            if value.peek(LitStr) {
                return Err(value
                    .error("use `wrap(output = report)` or `wrap(output = top)` without quotes"));
            }
            let value: Ident = value.parse()?;
            let output = match value.to_string().as_str() {
                "top" => WrapOutput::Top,
                "report" => WrapOutput::Report,
                _ => {
                    return Err(Error::new_spanned(
                        &value,
                        "`output` has to be `top` or `report`, like `wrap(output = report)`",
                    ));
                }
            };
            options.output = Some(output);
            return Ok(());
        }

        if inner.path.is_ident("std_error") {
            if options.std_error {
                return Err(inner.error("you already set `std_error`, drop the duplicate"));
            }
            if inner.input.peek(syn::token::Eq) || inner.input.peek(syn::token::Paren) {
                return Err(inner.error(
                    "leave the value off `std_error`, like `wrap(std_error, output = report)`",
                ));
            }
            options.std_error = true;
            return Ok(());
        }

        Err(inner.error("use `name = ...`, `output = ...` or `std_error` in `wrap(..)`"))
    })?;

    if options.std_error && options.output.is_none() {
        return Err(meta.error(
            "`std_error` needs to know what to print, add `output = report` or `output = top`",
        ));
    }

    Ok(options)
}

pub fn format(meta: &syn::meta::ParseNestedMeta<'_>, options: &mut FormatOptions) -> Result<()> {
    let (slot, name) = if meta.path.is_ident("fmt_display") {
        (&mut options.display, "fmt_display")
    } else if meta.path.is_ident("fmt_display_alt") {
        (&mut options.display_alt, "fmt_display_alt")
    } else if meta.path.is_ident("fmt_debug") {
        (&mut options.debug, "fmt_debug")
    } else {
        (&mut options.shared, "fmt")
    };
    if slot.is_some() {
        return Err(meta.error(format!("you already set `{name}`, drop the duplicate")));
    }
    if !meta.input.peek(syn::Token![=]) {
        return Err(meta.error(format!(
            "use `#[er({name} = \"couldn't open file\")]` or drop `{name}`"
        )));
    }
    *slot = Some(format_value(meta.value()?)?);
    Ok(())
}

pub fn format_value(input: syn::parse::ParseStream<'_>) -> Result<FormatValue> {
    if input.peek(LitStr) {
        Ok(FormatValue::Literal(input.parse()?))
    } else {
        let path = input.parse().map_err(|_| {
            Error::new(
                input.span(),
                "give it a format string like `\"couldn't open {path}\"` or a function like `Self::summary`",
            )
        })?;
        Ok(FormatValue::Function(path))
    }
}

pub struct VariantOptions {
    pub format: FormatOptions,
    pub no_new: bool,
    pub default: bool,
}

pub fn variant(attributes: &[Attribute]) -> Result<VariantOptions> {
    const EXPECTED: &str = "on a variant you can use `fmt`, `fmt_display`, `fmt_display_alt`, `fmt_debug`, `default` or `no_new`";
    let mut format_options = FormatOptions::default();
    let mut skip_constructors = false;
    let mut default_variant = false;
    for attribute in er_attributes(attributes) {
        require_list(attribute, EXPECTED)?;
        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("no_new") {
                return no_new(&meta, &mut skip_constructors);
            }
            if meta.path.is_ident("default") {
                if default_variant {
                    return Err(meta.error("you already set `default`, drop the duplicate"));
                }
                if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                    return Err(
                        meta.error("just write `#[er(default)]` on a variant, without a value")
                    );
                }
                default_variant = true;
                return Ok(());
            }
            if !meta.path.is_ident("fmt")
                && !meta.path.is_ident("fmt_display")
                && !meta.path.is_ident("fmt_display_alt")
                && !meta.path.is_ident("fmt_debug")
            {
                if meta.path.is_ident("wrap") || meta.path.is_ident("crate") {
                    return Err(meta.error("`wrap` and `crate` go on the enum"));
                }

                let field_option = [
                    "fmt_skip",
                    "fmt_censor",
                    "exact",
                    "source",
                    "show_in_parent",
                    "src_location",
                ]
                .into_iter()
                .find(|name| meta.path.is_ident(name));
                if let Some(name) = field_option {
                    return Err(meta.error(format!("`{name}` goes on a field, not on the variant")));
                }

                return Err(meta.error(EXPECTED));
            }
            format(&meta, &mut format_options)?;
            Ok(())
        })?;
    }

    Ok(VariantOptions {
        format: format_options,
        no_new: skip_constructors,
        default: default_variant,
    })
}

fn default_expression(input: ParseStream<'_>) -> Result<Expr> {
    let fork = input.fork();
    if let Ok(expression) = fork.parse::<Expr>()
        && (fork.is_empty() || fork.peek(syn::Token![,]))
    {
        input.advance_to(&fork);
        return Ok(expression);
    }

    let mut tokens = TokenStream::new();
    while !input.is_empty() && !input.peek(syn::Token![,]) {
        tokens.extend([input.parse::<TokenTree>()?]);
    }
    if tokens.is_empty() {
        return Err(input.error("write `#[er(default)]` or `#[er(default = expr)]`"));
    }

    Ok(Expr::Verbatim(tokens))
}

pub fn field(attributes: &[Attribute]) -> Result<FieldOptions> {
    const EXPECTED: &str = "on a field you can use `fmt_skip`, `fmt_censor`, `exact`, `default` or `src_location`. With `Er` you can also use `source` and `show_in_parent`";

    let mut mode = FieldMode::Normal;
    let mut exact = None;
    let mut source = None;
    let mut show_in_parent = None;
    let mut default = None;
    let mut src_location = false;

    for attribute in er_attributes(attributes) {
        require_list(attribute, EXPECTED)?;

        attribute.parse_nested_meta(|meta| {
            if meta.path.is_ident("into_top") || meta.path.is_ident("into_snapshot") {
                return Err(meta.error("`into_top` and `into_snapshot` are gone, hand the report out next to your error, `Result<T, (MyError, String)>` from `.er_split()`"));
            }

            if meta.path.is_ident("into_report_string") {
                return Err(meta.error("`into_report_string` is gone, hand the report out next to your error with `.er_split()`, `Result<T, (MyError, String)>`"));
            }

            if meta.path.is_ident("src_location") {
                if src_location {
                    return Err(meta.error("you already set `src_location`, drop the duplicate"));
                }
                if default.is_some() {
                    return Err(meta.error("`src_location` fills itself in where the error is made, it can't have a `default` too"));
                }
                if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                    return Err(meta.error("just write `#[er(src_location)]`, without a value"));
                }
                src_location = true;
                return Ok(());
            }

            if meta.path.is_ident("default") {
                if src_location {
                    return Err(meta.error("`src_location` fills itself in where the error is made, it can't have a `default` too"));
                }
                if default.is_some() {
                    return Err(meta.error("you already set `default`, drop the duplicate"));
                }
                default = Some(if meta.input.peek(syn::Token![=]) {
                    FieldDefault::Expression(default_expression(meta.value()?)?)
                } else {
                    if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                        return Err(meta.error("write `#[er(default)]` or `#[er(default = expr)]`"));
                    }
                    FieldDefault::Trait
                });
                return Ok(());
            }

            if meta.path.is_ident("source") {
                if source.is_some() {
                    return Err(meta.error("you already set `source`, drop the duplicate"));
                }
                let mut mode = SourceMode::Normal;
                if meta.input.peek(syn::token::Paren) {
                    meta.parse_nested_meta(|inner| {
                        if !inner.path.is_ident("deref") {
                            return Err(inner.error("use `source` or `source(deref)`"));
                        }
                        if mode == SourceMode::Deref {
                            return Err(inner.error("you already set `deref`, drop the duplicate"));
                        }
                        if !inner.input.is_empty() && !inner.input.peek(syn::token::Comma) {
                            return Err(inner.error("just write `source(deref)`, without a value"));
                        }
                        mode = SourceMode::Deref;
                        Ok(())
                    })?;
                    if mode == SourceMode::Normal {
                        return Err(meta.error("write `source`, or `source(deref)` for a pointer alias"));
                    }
                }
                if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                    return Err(meta.error("just write `#[er(source)]` or `#[er(source(deref))]`, without a value"));
                }
                source = Some(mode);
                return Ok(());
            }

            if meta.path.is_ident("show_in_parent") {
                if show_in_parent.is_some() {
                    return Err(meta.error("you already set `show_in_parent`, drop the duplicate"));
                }
                if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                    return Err(meta.error("leave the value off `show_in_parent`, like `#[er(source, show_in_parent)]`"));
                }
                show_in_parent = Some(meta.path.clone());
                return Ok(());
            }

            if meta.path.is_ident("exact") {
                if exact.is_some() {
                    return Err(meta.error("you already set `exact`, drop the duplicate"));
                }
                if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                    return Err(meta.error("just write `#[er(exact)]`, without a value"));
                }
                exact = Some(meta.path.clone());
                return Ok(());
            }

            let found = if meta.path.is_ident("fmt_skip") {
                FieldMode::Skip
            } else if meta.path.is_ident("fmt_censor") {
                FieldMode::Censor
            } else if meta.path.is_ident("fmt") {
                return Err(meta.error("`fmt` doesn't go on a field, put it on the struct or variant"));
            } else if meta.path.is_ident("fmt_display")
                || meta.path.is_ident("fmt_display_alt")
                || meta.path.is_ident("fmt_debug")
            {
                return Err(
                    meta.error("`fmt_display`, `fmt_display_alt` and `fmt_debug` don't go on a field, put them on the struct, enum or variant")
                );
            } else if meta.path.is_ident("no_new") {
                return Err(meta.error("`no_new` goes on the type or an enum variant"));
            } else if meta.path.is_ident("wrap") || meta.path.is_ident("crate") {
                return Err(meta.error("`wrap` and `crate` go on the struct or enum"));
            } else {
                return Err(meta.error(EXPECTED));
            };

            if mode == found {
                return Err(meta.error("set twice, drop one"));
            }
            if mode != FieldMode::Normal {
                return Err(meta.error("pick `fmt_skip` or `fmt_censor`, not both"));
            }

            if !meta.input.is_empty() && !meta.input.peek(syn::token::Comma) {
                return Err(meta.error("write `fmt_skip` and `fmt_censor` on their own, without a value"));
            }

            mode = found;
            Ok(())
        })?;
    }

    if let Some(flag) = &show_in_parent {
        if source.is_none() {
            return Err(Error::new_spanned(
                flag,
                "`show_in_parent` only works on a source field, `#[er(source, show_in_parent)]`",
            ));
        }
        if mode == FieldMode::Skip {
            return Err(Error::new_spanned(
                flag,
                "`show_in_parent` and `fmt_skip` fight each other, pick one",
            ));
        }
    }

    if let Some(exact) = exact.as_ref().filter(|_| src_location) {
        return Err(Error::new_spanned(
            exact,
            "`src_location` fills itself in, there's nothing to make `exact`, drop the `exact`",
        ));
    }

    let source = source.map(|mode| SourceOptions {
        mode,
        show_in_parent: show_in_parent.is_some(),
    });

    Ok(FieldOptions {
        mode,
        exact: exact.is_some(),
        takes_inner: false,
        source,
        default,
        src_location,
    })
}
