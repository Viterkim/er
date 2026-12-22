use crate::render::write_location;
use core::{
    fmt::{self, Debug, Formatter, Result},
    panic::Location,
};

#[inline(never)]
pub fn debug_struct(
    formatter: &mut Formatter<'_>,
    name: &str,
    fields: &[(&str, &dyn Debug)],
) -> Result {
    if !formatter.alternate() {
        formatter.write_str(name)?;
        if let Some(((first_name, first_value), rest)) = fields.split_first() {
            formatter.write_str(" { ")?;
            formatter.write_str(first_name)?;
            formatter.write_str(": ")?;
            first_value.fmt(formatter)?;
            for &(field, value) in rest {
                formatter.write_str(", ")?;
                formatter.write_str(field)?;
                formatter.write_str(": ")?;
                value.fmt(formatter)?;
            }
            formatter.write_str(" }")?;
        }
        return Ok(());
    }

    let mut builder = formatter.debug_struct(name);
    for &(field, value) in fields {
        builder.field(field, value);
    }

    builder.finish()
}

#[inline(never)]
pub fn debug_field(
    formatter: &mut Formatter<'_>,
    (name, (field, value)): (&str, (&str, &dyn Debug)),
) -> Result {
    debug_struct(formatter, name, &[(field, value)])
}

#[inline(never)]
pub fn debug_tuple(formatter: &mut Formatter<'_>, name: &str, fields: &[&dyn Debug]) -> Result {
    if !formatter.alternate() && !name.is_empty() {
        formatter.write_str(name)?;
        if let Some((&first, rest)) = fields.split_first() {
            formatter.write_str("(")?;
            first.fmt(formatter)?;
            for &value in rest {
                formatter.write_str(", ")?;
                value.fmt(formatter)?;
            }
            formatter.write_str(")")?;
        }
        return Ok(());
    }

    let mut builder = formatter.debug_tuple(name);
    for &value in fields {
        builder.field(value);
    }

    builder.finish()
}

#[inline(never)]
pub fn debug_tuple_field(
    formatter: &mut Formatter<'_>,
    (name, value): (&str, &dyn Debug),
) -> Result {
    debug_tuple(formatter, name, &[value])
}

// A list would do, but this ends up in every single error and rustc is a lot slower with the list.
macro_rules! few_fields {
    ($named:ident $tuple:ident $($field:ident $value:ident),+) => {
        #[inline(never)]
        #[allow(clippy::too_many_arguments)]
        pub fn $named(
            formatter: &mut Formatter<'_>,
            name: &str,
            $($field: &str, $value: &dyn Debug),+
        ) -> Result {
            debug_struct(formatter, name, &[$(($field, $value)),+])
        }

        #[inline(never)]
        pub fn $tuple(formatter: &mut Formatter<'_>, name: &str, $($value: &dyn Debug),+) -> Result {
            debug_tuple(formatter, name, &[$($value),+])
        }
    };
}
few_fields!(named_1 tuple_1 a first);
few_fields!(named_2 tuple_2 a first, b second);
few_fields!(named_3 tuple_3 a first, b second, c third);
few_fields!(named_4 tuple_4 a first, b second, c third, d fourth);

pub struct ShortLocation<'a>(pub &'a Location<'a>);
impl Debug for ShortLocation<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        write_location(formatter, self.0)
    }
}

pub struct Censored;

macro_rules! censored {
    ($($format:ident),*) => {
        $(
            impl fmt::$format for Censored {
                fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
                    formatter.pad("*CENSORED*")
                }
            }
        )*
    };
}
censored!(
    Display, Debug, Binary, Octal, LowerHex, UpperHex, LowerExp, UpperExp, Pointer
);
