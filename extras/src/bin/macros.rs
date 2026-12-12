use er::*;
use er_extras::probe::{Library, prepare, write};
use std::{
    fs::File,
    process::{Command, Stdio},
};

type Source = fn(Library) -> String;

const CALLS: [(&str, &str); 6] = [
    ("er_bail!(85)", "er::er_bail!(85)"),
    (
        "er_bail!(85, cause)",
        "er::er_bail!(85, read(1).unwrap_err())",
    ),
    ("er_all!, 2 results", "er::er_all!(85, [read(1), read(2)])"),
    (
        "er_all!, 4 results",
        "er::er_all!(85, [read(1), read(2), read(3), read(4)])",
    ),
    (
        "er_try!, 2 results",
        "er::er_try!(85, [read(1), read(2)]).map(|_| ())",
    ),
    (
        "er_try!, 4 results",
        "er::er_try!(85, [read(1), read(2), read(3), read(4)]).map(|_| ())",
    ),
];

fn unit_struct(library: Library) -> String {
    let derive = library.derive();
    let message = library.message("could not start");

    format!("{derive} {message} pub struct StartError;")
}

fn two_fields(library: Library) -> String {
    let derive = library.derive();
    let message = library.message("{host} on port {port}");

    format!("{derive} {message} pub struct PortError {{ pub host: String, pub port: u16 }}")
}

fn three_variants(library: Library) -> String {
    let derive = library.derive();
    let missing = library.message("no file");
    let read = library.message("can't read {path}");
    let parse = library.message("line {line} is wrong");

    format!(
        "{derive} pub enum LoadError {{
            {missing} Missing,
            {read} Read {{ path: String }},
            {parse} Parse {{ path: String, line: u32 }},
        }}"
    )
}

#[derive(Er)]
pub enum ExpandErr {
    Run { library: Library },
    Failed { library: Library, code: String },
}
fn expand(library: Library, code: &str) -> ErResult<usize, ExpandErr> {
    let folder = library.folder();
    write(&folder.join("src/lib.rs"), code).er(|| ExpandErr::run(library))?;

    let log = File::create(folder.join("cargo.log")).er(|| ExpandErr::run(library))?;
    let output = Command::new(env!("CARGO"))
        .args(["rustc", "--quiet", "--lib", "--", "-Zunpretty=expanded"])
        .current_dir(&folder)
        .env("CARGO_TARGET_DIR", folder.join("target/expanded"))
        .env("RUSTC_BOOTSTRAP", "1")
        .stdout(Stdio::piped())
        .stderr(log)
        .output()
        .er(|| ExpandErr::run(library))?;

    if !output.status.success() {
        er_bail!(ExpandErr::failed(library, code));
    }

    let text = output
        .stdout
        .iter()
        .filter(|byte| !byte.is_ascii_whitespace());
    Ok(text.count())
}

fn main() -> ErMain {
    for library in Library::ALL {
        prepare(library).er(())?;
    }

    let errors: [(_, Source); 3] = [
        ("Unit struct", unit_struct),
        ("Two fields", two_fields),
        ("Three variants", three_variants),
    ];

    for (name, code) in errors {
        println!("\n{name}:");

        for library in Library::ALL {
            let empty = expand(library, "").er(())?;
            let full = expand(library, &code(library)).er(())?;
            println!("{:10} {:5} bytes", library.name(), full - empty);
        }
    }

    let setup = "#[derive(er::Er)] pub struct PortErr { pub port: u16 }
        pub fn read(port: u16) -> Result<u16, std::fmt::Error> { Ok(port) }";
    let empty = expand(
        Library::Er,
        &format!("{setup} pub fn run() -> er::ErResult<(), PortErr> {{ }}"),
    )
    .er(())?;

    println!("\nEr's macros:");
    for (name, call) in CALLS {
        let code = format!("{setup} pub fn run() -> er::ErResult<(), PortErr> {{ {call} }}");
        println!(
            "{name:20} {:5} bytes",
            expand(Library::Er, &code).er(())? - empty
        );
    }

    Ok(())
}
