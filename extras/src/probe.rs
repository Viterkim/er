use er::*;
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub enum Library {
    Er,
    Thiserror,
    Snafu,
}
impl Library {
    pub const ALL: [Self; 3] = [Self::Er, Self::Thiserror, Self::Snafu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Er => "Er",
            Self::Thiserror => "thiserror",
            Self::Snafu => "SNAFU",
        }
    }

    pub fn folder(self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target/compile")
            .join(self.name())
    }

    fn manifest(self) -> String {
        let dependency = match self {
            Self::Er => concat!("er = { path = \"", env!("CARGO_MANIFEST_DIR"), "/../er\" }"),
            Self::Thiserror => "thiserror = \"*\"",
            Self::Snafu => "snafu = \"*\"",
        };

        format!(
            "[package]\nname = \"er-extras\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
            [dependencies]\n{dependency}\n\n[workspace]\n"
        )
    }

    pub fn derive(self) -> &'static str {
        match self {
            Self::Er => "#[derive(er::Er)]",
            Self::Thiserror => "#[derive(Debug, thiserror::Error)]",
            Self::Snafu => "#[derive(Debug, snafu::Snafu)]",
        }
    }

    pub fn message(self, text: &str) -> String {
        match self {
            Self::Er => String::new(),
            Self::Thiserror => format!("#[error(\"{text}\")]"),
            Self::Snafu => format!("#[snafu(display(\"{text}\"))]"),
        }
    }
}

#[derive(Er)]
pub struct WriteErr {
    pub path: PathBuf,
}
pub fn write(path: &Path, text: &str) -> ErResult<(), WriteErr> {
    fs::write(path, text).er(path)
}

#[derive(Er)]
pub struct PrepareErr {
    pub library: Library,
}
pub fn prepare(library: Library) -> ErResult<(), PrepareErr> {
    let folder = library.folder();
    fs::create_dir_all(folder.join("src")).er(library)?;

    write(&folder.join("Cargo.toml"), &library.manifest()).er(library)?;
    write(&folder.join("src/lib.rs"), "").er(library)?;

    let lockfile = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock");
    fs::copy(lockfile, folder.join("Cargo.lock")).er(library)?;
    cargo(library, "metadata").er(library)?;

    Ok(())
}

#[derive(Er)]
pub enum CargoErr {
    Run { command: String },
    Failed { command: String, log: PathBuf },
}
pub fn cargo(library: Library, command: &str) -> ErResult<Duration, CargoErr> {
    let folder = library.folder();
    let log = folder.join("cargo.log");
    let output = File::create(&log).er(|| CargoErr::run(command))?;

    let start = Instant::now();
    let status = Command::new(env!("CARGO"))
        .arg(command)
        .current_dir(&folder)
        .env("CARGO_INCREMENTAL", "0")
        .env("CARGO_TARGET_DIR", folder.join("target"))
        .stdout(output.try_clone().er(|| CargoErr::run(command))?)
        .stderr(output)
        .status()
        .er(|| CargoErr::run(command))?;

    if !status.success() {
        er_bail!(CargoErr::failed(command, log));
    }

    Ok(start.elapsed())
}
