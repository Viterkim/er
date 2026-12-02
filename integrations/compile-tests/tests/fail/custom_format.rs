use er::*;

#[derive(Er)]
#[er(fmt = "first", fmt = "second")]
pub struct Duplicate;

#[derive(Er)]
#[er(fmt = 7)]
pub struct NotText;

#[derive(Er)]
#[er(fmt = "enum")]
pub enum EnumFormat { Variant }

#[derive(Er)]
pub struct FieldFormat {
    #[er(fmt = "field")]
    pub field: u8,
}

#[derive(Er)]
#[er(fmt = "{missing}")]
pub struct Missing { pub field: u8 }

#[derive(Er)]
#[er(fmt = "{hidden}")]
pub struct Skipped { #[er(fmt_skip)] pub hidden: u8 }

#[derive(Er)]
#[er(fmt = "{value:secret$}")]
pub struct SecretCount { pub value: u8, #[er(fmt_censor)] pub secret: usize }

#[derive(Er)]
#[er(fmt = "{0:q}")]
pub struct BadTrait(pub u8);

#[derive(Er)]
#[er(fmt = "{0")]
pub struct OpenBrace(pub u8);

#[derive(Er)]
#[er(fmt = "bad }")]
pub struct CloseBrace;

#[derive(Er)]
#[er(fmt = "{1}")]
pub struct MissingPosition(pub u8);

#[derive(Er)]
#[er(fmt = "{value:.}")]
pub struct MissingPrecision { pub value: f64 }

#[derive(Er)]
pub enum DuplicateVariant {
    #[er(fmt = "one")]
    #[er(fmt = "two")]
    Variant,
}

#[derive(Er)]
#[er(fmt = "{value:width$}")]
pub struct SkippedCount { pub value: u8, #[er(fmt_skip)] pub width: usize }

pub fn main() {}
