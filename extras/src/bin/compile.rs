use er::*;
use er_extras::probe::{Library, cargo, prepare, write};
use std::{
    fs::{self, File},
    time::{Duration, SystemTime},
};

fn source(library: Library, errors: usize) -> String {
    let derive = library.derive();

    (0..errors)
        .map(|i| {
            let (error, value) = match i % 3 {
                0 => (
                    format!("{}\npub struct Error{i};", library.message("failed")),
                    format!("Error{i}"),
                ),
                1 => (
                    format!(
                        "{}\npub struct Error{i} {{\n    pub host: u32,\n    pub port: u16,\n}}",
                        library.message("host {host} on port {port}")
                    ),
                    format!("Error{i} {{ host, port: 85 }}"),
                ),
                _ => (
                    format!(
                        "pub enum Error{i} {{\n    {}\n    Host{i} {{ host: u32 }},\n    {}\n    Busy{i},\n}}",
                        library.message("host {host}"),
                        library.message("busy")
                    ),
                    format!("Error{i}::Host{i} {{ host }}"),
                ),
            };
            let host = if i % 3 == 0 { "_host" } else { "host" };

            format!(
                "{derive}\n{error}\npub fn run{i}({host}: u32) -> Result<(), Error{i}> {{\n    Err({value})\n}}\n\n"
            )
        })
        .collect()
}

#[derive(Er)]
pub struct ColdErr {
    pub library: Library,
}
fn cold(library: Library) -> ErResult<Duration, ColdErr> {
    let target = library.folder().join("target");
    if target.exists() {
        fs::remove_dir_all(target).er(library)?;
    }

    cargo(library, "build").er(library)
}

#[derive(Er)]
pub struct WarmErr {
    pub library: Library,
    pub command: String,
}
fn warm(library: Library, command: &str) -> ErResult<Duration, WarmErr> {
    let file = library.folder().join("src/lib.rs");
    File::options()
        .append(true)
        .open(file)
        .er((library, command))?
        .set_modified(SystemTime::now())
        .er((library, command))?;

    cargo(library, command).er((library, command))
}

fn rounds<E>(
    count: usize,
    run: impl Fn(Library) -> ErResult<Duration, E>,
) -> ErResult<[(Library, u128); 3], E> {
    let mut samples = [const { Vec::new() }; 3];
    for round in 0..count {
        for index in 0..3 {
            let index = (index + round) % 3;
            samples[index].push(run(Library::ALL[index])?.as_millis());
        }
    }

    Ok(std::array::from_fn(|index| {
        samples[index].sort();
        (Library::ALL[index], samples[index][count / 2])
    }))
}

#[derive(Er)]
pub struct WriteErrorsErr {
    pub library: Library,
}
fn write_errors(errors: usize) -> ErResult<(), WriteErrorsErr> {
    for library in Library::ALL {
        let file = library.folder().join("src/lib.rs");
        write(&file, &source(library, errors)).er(library)?;
    }

    Ok(())
}

fn main() -> ErMain {
    for library in Library::ALL {
        prepare(library).er(())?;
    }

    for errors in [10, 50] {
        write_errors(errors).er(())?;

        let mut times = rounds(3, cold).er(())?;
        times.sort_by_key(|(_, time)| *time);

        println!("\nCold build (deps + {errors} errors):");
        for (library, time) in times {
            println!("{:10} {time:5} ms", library.name());
        }
    }

    for (errors, count) in [(10, 5), (100, 5), (500, 5), (5000, 3)] {
        write_errors(errors).er(())?;

        for command in ["check", "build"] {
            rounds(1, |library| warm(library, command)).er(())?;
        }

        let checks = rounds(count, |library| warm(library, "check")).er(())?;
        let builds = rounds(count, |library| warm(library, "build")).er(())?;
        let mut times: Vec<_> = checks.into_iter().zip(builds).collect();
        times.sort_by_key(|((_, check), _)| *check);

        println!("\n{errors} errors (check / build):");
        for ((library, check), (_, build)) in times {
            println!("{:10} {check:5} ms / {build:4} ms", library.name());
        }
    }

    Ok(())
}
