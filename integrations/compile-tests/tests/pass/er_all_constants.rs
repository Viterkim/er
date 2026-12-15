#![allow(non_upper_case_globals)]

use er::*;

const __er_value_0: u8 = 7;

macro_rules! input {
    () => {
        Ok::<_, std::fmt::Error>(__er_value_0)
    };
}

#[derive(Er)]
pub struct Batch;

fn main() {
    let result: ErResult<_, Batch> = er_all!(
        (),
        [
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
            input!(),
        ]
    );

    assert_eq!(result.er_unwrap().0, __er_value_0);
}
