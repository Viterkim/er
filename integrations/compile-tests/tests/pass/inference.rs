// Shapes that broke at some point. Compiling is the test.
use er::*;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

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
    let resolved = dir.canonicalize().er::<CheckErr>(|_| (server, "Resolve", Some(dir.to_path_buf())));
    let listed = dir.read_dir().er::<CheckErr>(e("List"));

    er_all!((), [resolved, listed])?;
    Ok(())
}

pub fn metadata(server: &str, path: &Path) -> ErResult<(), CheckErr> {
    path.metadata().er((server, "Read metadata", path))?;
    path.metadata().er((server, "Read metadata"))?;

    Ok(())
}

pub fn client_metadata(server: &str, path: &Path) -> ErResult<(), ClientCheckErr> {
    path.metadata().er((server, "Read metadata", path))?;

    Ok(())
}

#[derive(Er)]
pub struct RetryErr {
    pub msg: &'static str,
    #[er(default)]
    pub attempt: Option<u32>,
}
pub fn retry() -> ErResult<(), RetryErr> {
    Err(fmt::Error).er(("Retry", 85))
}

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
    if let Err(error) = save().er_val::<SaveErr>(|raw| (id, "Save", raw)) {
        let _report = error.er_report();
    }
}

#[derive(Er)]
pub struct PortErr {
    pub input: String,
}
pub fn port(input: &str) -> ErResult<u16, PortErr> {
    input.parse().er(input)
}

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
    er_until_ok!((fps, "Open"), [#[cfg(any())] nvenc(), #[cfg(all())] nvenc()])?;

    if vaapi.is_err() {
        er_bail!((fps, "No encoder"), [#[cfg(any())] nvenc(), vaapi]);
    }
    Err(tree)
}

pub fn capture<E: Error + 'static>(error: &ErTree<E>) -> String {
    error.er_report()
}
pub fn split<E: Error + 'static>(error: ErTree<E>) -> (E, String) {
    error.er_split()
}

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

#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub result: Option<Result<(), ErSharedTree<ChecksErr>>>,
}

fn main() {}
