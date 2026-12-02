#![deny(deprecated)]

use er::{Er, ErTree};
use std::fmt;

#[derive(Er)]
pub enum Outer {
    #[allow(deprecated)]
    Failed(#[er(fmt_skip)] ErTree<fmt::Error>),
}

fn main() {}
