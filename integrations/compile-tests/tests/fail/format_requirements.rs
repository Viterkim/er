use er::*;

#[derive(Debug)]
pub struct NotDisplay;

#[derive(Er)]
#[er(fmt = "{value}")]
pub struct DisplayField { pub value: NotDisplay }

#[derive(Er)]
#[er(fmt = "{value:width$}")]
pub struct CountField { pub value: u8, pub width: String }

#[derive(Er)]
#[er(fmt = "{value:x}")]
pub struct GenericField<T> { pub value: T }

pub fn main() {
    let error = GenericField::new("not a number");
    println!("{error}");
}
