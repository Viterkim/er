#![deny(warnings)]

use er::{Er, ErTree};

#[derive(Er)]
pub struct Stored {
    #[er(fmt_skip)]
    pub error: Box<ErTree<std::fmt::Error>>,
}

fn main() {}
