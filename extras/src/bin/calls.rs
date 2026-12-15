use er::*;
use er_extras::{
    bench::{Case, measure, print},
    payload::{Port, bind, path},
};
use std::{hint::black_box, io, path::PathBuf};

#[derive(Er)]
pub struct StartErr;

#[derive(Er)]
pub struct PortErr {
    pub port: u32,
}

#[derive(Er)]
pub struct LoadErr {
    pub path: PathBuf,
}

#[derive(Er)]
pub enum ModeErr {
    Missing,
    Unknown { mode: u32 },
}

fn works() -> Result<u32, Port> {
    bind(85, black_box(false))
}

fn fails() -> Result<u32, Port> {
    bind(85, black_box(true))
}

fn many(failing: impl Fn(u32) -> bool) -> impl Iterator<Item = Result<u32, Port>> {
    (0..black_box(256)).map(move |port| bind(port, failing(port)))
}

fn flat(width: u32) -> ErTree<StartErr> {
    er_new!((), (0..width).map(Port))
}

macro_rules! cases {
    ($table:literal: $($name:literal => $run:expr,)+) => {
        [$(Case::new($table, $name, $run)),+]
    };
}

fn main() -> ErMain {
    let mut cases = Vec::new();

    cases.extend(cases! { "Make an error":
        "er_bail!(())" => |_| -> ErResult<(), StartErr> { er_bail!(()) },
        "er_bail!(port)" => |port| -> ErResult<(), PortErr> { er_bail!(port) },
        "er_bail!(port, cause)" => |port| -> ErResult<(), PortErr> { er_bail!(port, Port(85)) },
        "er_new!(port, [a, b, c])" => |port| -> ErTree<PortErr> { er_new!(port, [Port(1), Port(2), Port(3)]) },
    });

    cases.extend(cases! { "Context when it works":
        ".er(())" => |_| -> ErResult<u32, StartErr> { works().er(()) },
        ".er(port)" => |port| -> ErResult<u32, PortErr> { works().er(port) },
        ".er(path)" => |_| -> ErResult<u32, LoadErr> { works().er(path()) },
        ".er(|| ModeErr::missing())" => |_| -> ErResult<u32, ModeErr> { works().er(|| ModeErr::missing()) },
        ".er_with(|err| err.0)" => |_| -> ErResult<u32, PortErr> { works().er_with(|err| err.0) },
    });

    cases.extend(cases! { "Context when it fails":
        ".er(())" => |_| -> ErResult<u32, StartErr> { fails().er(()) },
        ".er(port)" => |port| -> ErResult<u32, PortErr> { fails().er(port) },
        ".er(path)" => |_| -> ErResult<u32, LoadErr> { fails().er(path()) },
        ".er(|| ModeErr::missing())" => |_| -> ErResult<u32, ModeErr> { fails().er(|| ModeErr::missing()) },
        ".er(|| ModeErr::unknown(mode))" => |mode| -> ErResult<u32, ModeErr> { fails().er(|| ModeErr::unknown(mode)) },
        ".er_with(|err| err.0)" => |_| -> ErResult<u32, PortErr> { fails().er_with(|err| err.0) },
        ".er(port).er_split()" => |port| -> ErSplit<u32, PortErr> { fails().er(port).er_split() },
    });

    cases.extend(cases! { "Three results":
        "er_all! all work" => |_| -> ErResult<_, StartErr> { er_all!((), [works(), works(), works()]) },
        "er_all! one fails" => |_| -> ErResult<_, StartErr> { er_all!((), [works(), fails(), works()]) },
        "er_all! all fail" => |_| -> ErResult<_, StartErr> { er_all!((), [fails(), fails(), fails()]) },
    });

    cases.extend(cases! { "Until one works":
        "er_until_ok! first works" => |_| -> ErResult<_, StartErr> { er_until_ok!((), [works(), fails()]) },
        "er_until_ok! second works" => |_| -> ErResult<_, StartErr> { er_until_ok!((), [fails(), works()]) },
        "er_until_ok! none work" => |_| -> ErResult<_, StartErr> { er_until_ok!((), [fails(), fails()]) },
    });

    cases.extend(cases! { "256 results":
        "er_all! all work" => |_| -> ErResult<_, StartErr> { er_all!((), many(|_| false)) },
        "er_all! all fail" => |_| -> ErResult<_, StartErr> { er_all!((), many(|_| true)) },
        ".er_collect_all(()) all work" => |_| -> ErResult<Vec<u32>, StartErr> { many(|_| false).er_collect_all(()) },
        ".er_collect_all(()) last fails" => |_| -> ErResult<Vec<u32>, StartErr> { many(|port| port == 255).er_collect_all(()) },
        ".er_collect_all(()) all fail" => |_| -> ErResult<Vec<u32>, StartErr> { many(|_| true).er_collect_all(()) },
        ".er_add() in a loop" => |_| -> ErTree<StartErr> {
            many(|_| true).filter_map(Result::err).fold(er_new!(()), |tree, error| tree.er_add(error))
        },
    });

    let message = "the config is broken";
    let one = er_new!(PortErr { port: 85 });
    let caused: ErTree<StartErr> = er_new!((), [er_new!(PortErr { port: 85 })]);
    let long: ErTree<StartErr> = er_new!((), [io::Error::other(message.repeat(50))]);
    let lines: ErTree<StartErr> =
        er_new!((), [io::Error::other(format!("{message}\n").repeat(50))]);
    let wide = flat(500);

    cases.extend(cases! { "Reports":
        "One error" => move |_| one.er_report(),
        "One error with a cause" => move |_| caused.er_report(),
        "A long message" => move |_| long.er_report(),
        "A message with 50 lines" => move |_| lines.er_report(),
        "500 errors" => move |_| wide.er_report(),
    });

    let (walked, saved, shared) = (flat(500), flat(500), flat(500).er_share());

    cases.extend(cases! { "500 errors":
        ".er_walk_tree()" => move |_| walked.er_walk_tree().count(),
        ".er_snapshot()" => move |_| saved.er_snapshot(),
        "Clone an ErSharedTree" => move |_| shared.clone(),
    });

    print(&measure(env!("CARGO_BIN_NAME"), &cases).er(())?);
    Ok(())
}
