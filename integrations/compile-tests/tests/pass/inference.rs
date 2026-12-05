// Shapes that broke at some point. Compiling is the test.
use er::*;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

// Same first fields, so an untyped `let` only works while just one of these fits.
#[derive(Er)]
pub struct CheckErr {
    pub server: String,
    pub msg: &'static str,
    #[er(default)]
    pub path: Option<PathBuf>,
}

#[derive(Er)]
pub struct ClientCheckErr {
    pub server: Option<String>,
    pub msg: &'static str,
    #[er(default)]
    pub path: Option<PathBuf>,
}

#[derive(Er)]
pub struct ChecksErr;
pub fn checks(server: &str, dir: &Path) -> ErResult<(), ChecksErr> {
    let e = |msg| move |_| (server, msg);
    let resolved = dir.canonicalize().er(|_| (server, "Resolve", Some(dir.to_path_buf())));
    let listed = dir.read_dir().er(e("List"));

    er_all!((), [resolved, listed])
}

// A default `Option<PathBuf>` takes a `&Path`, or leave it off.
pub fn metadata(server: &str, path: &Path) -> ErResult<(), CheckErr> {
    path.metadata().er((server, "Read metadata", path))?;
    path.metadata().er((server, "Read metadata"))?;

    Ok(())
}

// `Option<u32>` stays exact so `85` infers.
#[derive(Er)]
pub struct RetryErr {
    pub msg: &'static str,
    #[er(default)]
    pub attempt: Option<u32>,
}
pub fn retry() -> ErResult<(), RetryErr> {
    Err(fmt::Error).er(("Retry", 85))
}

// Same thing through `.er_val()`.
#[derive(Debug)]
pub struct Raw;

#[derive(Debug)]
pub struct Data;
impl From<Raw> for Data {
    fn from(_: Raw) -> Self {
        Data
    }
}

#[derive(Er)]
pub struct SaveErr {
    pub id: u64,
    pub msg: &'static str,
    pub data: Data,
}

#[derive(Er)]
pub struct SavedErr {
    pub id: u64,
    pub msg: &'static str,
    pub data: Option<Data>,
}

fn save() -> Result<(), Raw> {
    Err(Raw)
}

pub fn save_all(id: u64) {
    if let Err(error) = save().er_val(|raw| (id, "Save", raw)) {
        let _report = error.er_report();
    }
}

// Another `.er()` impl that could fit a `Result` makes this ambiguous.
#[derive(Er)]
pub struct PortErr {
    pub input: String,
}
pub fn port(input: &str) -> ErResult<u16, PortErr> {
    input.parse().er(input)
}

// An item with its `#[cfg]` off drops out, like in an array.
#[derive(Er)]
pub struct EncodeErr {
    pub fps: u32,
    pub msg: &'static str,
}
fn nvenc() -> Result<(), fmt::Error> {
    Err(fmt::Error)
}
pub fn encode(fps: u32) -> ErResult<(), EncodeErr> {
    let vaapi = Err::<(), _>(fmt::Error);
    let tree = er_new!((fps, "Probe"), [#[cfg(any())] nvenc(), fmt::Error]);
    let tree = er_add!(tree, [#[cfg(any())] nvenc(), fmt::Error]);
    er_all!((fps, "Open"), [#[cfg(any())] nvenc(), #[cfg(all())] nvenc()])?;

    if vaapi.is_err() {
        er_bail!((fps, "No encoder"), [#[cfg(any())] nvenc(), vaapi]);
    }
    Err(tree)
}

// Generic code doesn't name the hidden input type.
pub fn capture<E: Error + 'static>(error: &ErTree<E>) -> String {
    error.er_report()
}
pub fn split<E: Error + 'static>(error: ErTree<E>) -> (E, String) {
    error.er_split()
}

// A plain `Ok` can't name the error for `.er_split()`, `ErOk` can.
#[derive(Er)]
pub struct FileErr {
    pub path: PathBuf,
}
pub async fn read(path: &Path) -> Result<Vec<u8>, (FileErr, String)> {
    async {
        let bytes = std::fs::read(path).er(path)?;
        ErOk(bytes)
    }
    .await
    .er_split()
}

// State holding a shared failure can derive these.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub result: Option<Result<(), ErSharedTree<ChecksErr>>>,
}

fn main() {}
