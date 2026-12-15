// The doc examples, compiling is the test.
#![allow(dead_code, unused)]

use er::*;
use std::fs::{self, File};
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::thread;

// README / examples.md: one error per function

#[derive(Er)]
pub struct FileErr {
    pub path: PathBuf,
}
pub fn read_file(path: &Path) -> ErResult<String, FileErr> {
    fs::read_to_string(path).er(path)
}

#[derive(Er)]
pub struct PortErr {
    pub input: String,
}
pub fn port(input: &str) -> ErResult<u16, PortErr> {
    input.parse().er(input)
}

#[derive(Er)]
pub struct ReadConfigFileErr;
pub fn read_config_file(path: &Path) -> ErResult<String, ReadConfigFileErr> {
    read_file(path).er(())
}

#[derive(Er)]
pub struct ConfigErr {
    pub port: String,
    pub enabled: String,
}
pub fn check_config_exit_early(path: &Path, port: &str, enabled: &str) -> ErResult<(), ConfigErr> {
    let e = (port, enabled);

    read_config_file(path).er(e)?;
    port.parse::<u16>().er(e)?;
    enabled.parse::<bool>().er(e)?;

    Ok(())
}
pub fn check_config_collect(path: &Path, port: &str, enabled: &str) -> ErResult<(), ConfigErr> {
    let e = (port, enabled);

    er_all!(
        e,
        [
            read_config_file(path),
            port.parse::<u16>(),
            enabled.parse::<bool>(),
        ]
    )?;

    Ok(())
}

#[derive(Er)]
pub struct ReadPortErr;
pub fn read_port(input: &str) -> ErResult<u16, ReadPortErr> {
    input.parse().er(())
}

#[derive(Er)]
pub struct LoadPortErr {
    pub path: PathBuf,
    pub msg: &'static str,
}
pub fn load_port(path: &Path) -> ErResult<u16, LoadPortErr> {
    let text = fs::read_to_string(path).er((path, "can't read port file"))?;
    let input = text.trim();

    if input.is_empty() {
        er_bail!((path, "no port given"));
    }

    port(input).er((path, "invalid port"))
}

// examples.md: Enum

#[derive(Er)]
pub enum ModeErr {
    Missing,
    Unknown { input: String },
}
pub fn read_mode(input: Option<&str>) -> ErResult<&str, ModeErr> {
    let mode = input.er(ModeErr::missing)?;

    if mode != "haandbold" {
        er_bail!(ModeErr::unknown(mode));
    }

    Ok(mode)
}

#[derive(Er)]
pub enum EncodeErr {
    #[er(default)]
    Failed(&'static str),
    TooLarge {
        bytes: usize,
        limit: usize,
    },
}
fn validate(msg: &str) -> io::Result<()> {
    Ok(())
}
pub fn encode(msg: &str) -> ErResult<(), EncodeErr> {
    validate(msg).er("invalid message")?;
    Ok(())
}

// examples.md: Use the previous error

#[derive(Er)]
pub struct DeviceErr {
    pub code: u8,
}
fn read_device() -> ErResult<(), DeviceErr> {
    Ok(())
}

#[derive(Er)]
pub struct AnalyzeErr {
    pub code: u8,
}
pub fn analyze() -> ErResult<(), AnalyzeErr> {
    read_device().er_with(|err| err.code)?;
    Ok(())
}

#[derive(Er)]
pub struct AnalyzeBatchErr {
    pub device_codes: Vec<u8>,
}
pub fn analyze_batch(result: ErResult<(), ChecksErr>) -> ErResult<(), AnalyzeBatchErr> {
    result.er_with_tree(|tree| {
        tree.er_find_all::<DeviceErr>()
            .map(|err| err.code)
            .collect::<Vec<_>>()
    })
}

// examples.md: Reusing context / closures

#[derive(Er)]
pub struct SyncErr {
    pub path: PathBuf,
    pub host: String,
    pub port: u16,
    pub msg: &'static str,
}
fn connect_to(host: &str, port: u16) -> io::Result<()> {
    Ok(())
}
fn upload(data: &str) -> io::Result<()> {
    Ok(())
}
pub fn sync(path: &Path, host: &str, port: u16) -> ErResult<(), SyncErr> {
    let e = |msg| (path, host, port, msg);

    let data = read_file(path).er(e("read file"))?;
    if data.is_empty() {
        er_bail!(e("empty file"));
    }

    connect_to(host, port).er(e("connect"))?;
    upload(&data).er(e("upload"))?;

    Ok(())
}

pub struct User;
impl User {
    pub fn name(&self) -> String {
        String::new()
    }
}
pub fn sync_user(path: &Path, host: &str, port: u16, user: User) -> ErResult<(), SyncErr> {
    let user = &user;
    let e = |msg| move |()| (path, user.name(), port, msg);

    read_file(path).er(e("read file"))?;
    connect_to(host, port).er(e("connect"))?;

    Ok(())
}

#[derive(Er)]
pub enum UploadErr {
    Failed {
        path: PathBuf,
        host: String,
        msg: &'static str,
    },
    Empty {
        path: PathBuf,
    },
}
pub fn upload_file(path: &Path, host: &str) -> ErResult<(), UploadErr> {
    let e = |msg| move || UploadErr::failed(path, host, msg);

    let data = read_file(path).er(e("read file"))?;
    if data.is_empty() {
        er_bail!(UploadErr::empty(path));
    }

    upload(&data).er(e("upload"))?;
    Ok(())
}

// examples.md: Print report / top error

pub fn print() -> ErMain {
    if let Err(error) = read_port("fakenumber") {
        eprintln!("{}", error.er_report());
    }

    let port = read_port("85").er_unwrap();
    let result: Result<u16, String> = read_port("85").er_report();

    if let Err(error) = read_file(Path::new("missing85")) {
        eprintln!("{}", error.er_report());
        eprintln!("{}", error.top);
        println!("File: {}", error.top.path.display());
    }

    read_port("85").er(())?;
    Ok(())
}

// examples.md: Helpers / Constructors, Default fields

#[derive(Er)]
pub struct ReadConfigErr {
    pub path: PathBuf,
    pub msg: String,
}
pub fn read_config(path: &Path) -> ErResult<String, ReadConfigErr> {
    fs::read_to_string(path).er((path, "load config"))
}

#[derive(Er)]
pub struct ReadInputErr {
    pub path: Option<PathBuf>,
    pub msg: String,
}
pub fn read_input(path: Option<&Path>) -> ErResult<String, ReadInputErr> {
    match path {
        Some(path) => fs::read_to_string(path).er((path, "load config")),
        None => io::read_to_string(io::stdin()).er(|()| (None, "read stdin")),
    }
}

#[derive(Er)]
pub struct ReadErr {
    pub path: PathBuf,
    #[er(default)]
    pub attempts: u8,
    #[er(default = 85)]
    pub size: u64,
}
pub fn read_defaults(path: &Path, len: u64) -> ErResult<(), ReadErr> {
    fs::read(path).er(path)?;
    fs::read(path).er((path, 3))?;
    fs::read(path).er((path, 3, len))?;
    Ok(())
}

// examples.md: Shared / References, Sharing / reusing errors

#[derive(Er)]
pub struct ReadSharedErr {
    pub path: ErShared<PathBuf>,
}
pub fn read_shared(path: PathBuf) -> ErResult<String, ReadSharedErr> {
    fs::read_to_string(&path).er(|()| path)
}

#[derive(Er)]
pub struct ReadMachineErr {
    pub path: ErShared<PathBuf>,
    pub machine: String,
}
pub fn read_machine(path: PathBuf, machine: &str) -> ErResult<String, ReadMachineErr> {
    read_shared(path).er_with(|err| (err.path.clone(), machine))
}

#[derive(Clone)]
pub struct Handle;

#[derive(Er)]
pub enum LoadErr {
    Config,
    Missing,
    Open { path: PathBuf },
}
fn load(path: &Path) -> ErResult<Handle, LoadErr> {
    Ok(Handle)
}

#[derive(Er)]
pub struct ViewErr;

#[derive(Clone)]
pub enum Message {
    Loaded(Result<Handle, ErSharedTree<LoadErr>>),
}
pub fn send_loaded(path: &Path) -> Message {
    Message::Loaded(load(path).er_share())
}
pub fn on_loaded(result: Result<Handle, ErSharedTree<LoadErr>>) -> ErResult<Handle, ViewErr> {
    result.er(())
}

pub struct Speaker;

#[derive(Er)]
pub struct OpenErr {
    pub device: String,
}
fn open_speaker() -> ErResult<Speaker, OpenErr> {
    Ok(Speaker)
}

#[derive(Er)]
pub struct CaptureErr {
    pub device: String,
}

pub struct Device {
    pub opened: Result<Speaker, ErSharedTree<OpenErr>>,
}
impl Device {
    pub fn open(&mut self) {
        self.opened = open_speaker().er_share();
    }

    pub fn capture(&self) -> ErResult<&Speaker, CaptureErr> {
        self.opened.as_ref().er_with(|err| err.device.clone())
    }
}

// examples.md: Non errors (ErFormat)

#[derive(ErFormat)]
pub struct Connection {
    pub host: String,
    pub port: u16,
}

#[derive(Er)]
pub struct ConnectErr {
    pub connection: Connection,
}
pub fn connection_error() {
    let connection = Connection::new("ComputerKatten", 85);
    let error = er_new!(ConnectErr::new(connection));

    println!("{}", error.top);
}

// examples.md: Collect values, er_all!

pub fn read_ports(inputs: &[&str]) -> ErResult<Vec<u16>, ReadPortErr> {
    er_all!((), inputs.iter().map(|input| input.parse::<u16>()))
}

#[derive(Er)]
pub struct ChecksErr {
    pub port: String,
    pub enabled: String,
}
pub fn read_inputs(port: &str, enabled: &str) -> ErResult<(u16, bool), ChecksErr> {
    let (port, enabled) = er_all!(
        (port, enabled),
        [port.parse::<u16>(), enabled.parse::<bool>()],
    )?;

    Ok((port, enabled))
}

#[derive(Er)]
pub struct SubErr(pub String);

#[derive(Er)]
pub struct PathConfigErr {
    pub path: PathBuf,
    pub port: String,
    pub enabled: String,
}
pub fn check_config(
    path: &Path,
    port: &str,
    enabled: &str,
) -> ErResult<(u16, bool, IpAddr), PathConfigErr> {
    let top_err = (path, port, enabled);
    let host = read_file(path).er(top_err)?;

    er_all!(
        top_err,
        [
            port.parse::<u16>().er::<SubErr>(port),
            enabled.parse::<bool>().er::<SubErr>(enabled),
            host.trim().parse::<IpAddr>().er::<SubErr>(&host),
        ]
    )
}

pub struct Encoder;
fn nvenc_open(fps: u32) -> io::Result<Option<Encoder>> {
    Ok(None)
}
fn vaapi_open(fps: u32) -> io::Result<Option<Encoder>> {
    Ok(None)
}

#[derive(Er)]
pub struct GpuErr(pub &'static str);

#[derive(Er)]
pub struct OpenEncoderErr {
    pub fps: u32,
}
pub fn open_encoder(fps: u32) -> ErResult<Encoder, OpenEncoderErr> {
    let (encoder, _) = er_until_ok!(
        fps,
        [
            nvenc_open(fps).er_flat().er::<GpuErr>("nvenc"),
            vaapi_open(fps).er_flat().er::<GpuErr>("vaapi"),
        ]
    )?;

    Ok(encoder)
}

pub struct Server;
impl Server {
    pub fn connect(&self) -> io::Result<Connection> {
        Ok(Connection::new("ComputerKatten", 85))
    }
}

#[derive(Er)]
pub struct ServersErr;
pub fn connect(servers: &[Server]) -> ErResult<Connection, ServersErr> {
    let (connection, _) = er_until_ok!((), servers.iter().map(Server::connect))?;
    Ok(connection)
}

pub async fn connect_async(servers: &[Server]) -> ErResult<Connection, ServersErr> {
    let mut failures = Vec::new();
    for server in servers {
        match async { server.connect() }.await {
            Ok(connection) => return Ok(connection),
            Err(error) => failures.push(error),
        }
    }

    er_bail!((), failures)
}

#[derive(Er)]
pub struct DeployErr {
    pub source: PathBuf,
    pub target: PathBuf,
    pub host: String,
    pub user: String,
}
pub fn deploy(
    source: &Path,
    target: &Path,
    host: &str,
    user: &str,
) -> Result<(), Box<ErTree<DeployErr>>> {
    let e = (source, target, host, user);

    let data = fs::read(source).er(e)?;
    fs::write(target, data).er(e)?;

    Ok(())
}
pub fn finished_error() -> Result<(), Box<ErTree<DeployErr>>> {
    er_bail!(DeployErr::new("app", "/srv/app", "server", "me"));
}

// examples.md: Add errors, Find original error

#[derive(Er)]
pub struct CloseErr;

pub struct Session;
impl Session {
    pub fn list_files(&self) -> io::Result<Vec<PathBuf>> {
        Ok(Vec::new())
    }

    pub fn close(self) -> Result<(), CloseErr> {
        Ok(())
    }
}

#[derive(Er)]
pub struct FilesErr;
pub fn files(session: Session) -> ErResult<Vec<PathBuf>, FilesErr> {
    let (files, ()) = er_all!((), [session.list_files(), session.close()])?;

    Ok(files)
}

#[derive(Er)]
pub struct ReadTextErr {
    pub path: PathBuf,
    pub msg: &'static str,
}

#[derive(Er)]
pub struct LoadTextErr;
pub fn load_text(path: &Path, backup: &Path) -> ErResult<String, LoadTextErr> {
    let (text, failed) = er_until_ok!(
        (),
        [
            fs::read_to_string(path).er::<ReadTextErr>((path, "main config")),
            fs::read_to_string(backup).er::<ReadTextErr>((backup, "backup")),
        ]
    )?;

    if let Some(failed) = failed {
        eprintln!("Using the backup\n{}", failed.er_report());
    }

    Ok(text)
}

pub fn add_more(error: ErTree<FileErr>, path: &Path, session: Session) -> ErTree<FileErr> {
    er_add!(error, [fs::remove_file(path), session.close()])
}

#[derive(Er)]
pub enum ImportErr {
    Rejected { path: PathBuf },
}
fn rollback_import() -> io::Result<()> {
    Ok(())
}
pub fn import(path: &Path) -> ErResult<(), ImportErr> {
    let error = ImportErr::rejected(path).er_add(rollback_import());

    er_bail!(error);
}

pub fn find() {
    if let Err(error) = load_text(Path::new("config.toml"), Path::new("backup.toml")) {
        if let Some(source) = error.er_find::<io::Error>() {
            println!("{:?}", source.kind());
        }

        for failed in error.er_find_all::<ReadTextErr>() {
            println!("{}", failed.path.display());
        }
    }
}

// examples.md: Public error

#[derive(Er)]
pub enum PortError {
    Missing,
    #[er(fmt = "Not a port: {input}")]
    InvalidPort {
        input: String,
    },
}
pub fn read_public_port(input: &str) -> Result<u16, (PortError, String)> {
    input
        .parse()
        .er(|| PortError::invalid_port(input))
        .er_split()
}
pub fn consume() {
    if let Err((PortError::InvalidPort { input }, report)) = read_public_port("nope") {
        eprintln!("Fix the port in your config: {input}\n{report}");
    }
}

pub struct Config;
fn parse(text: &str) -> Config {
    Config
}

#[derive(Er)]
pub enum ConfigError {
    Unreadable { path: PathBuf },
    Empty { path: PathBuf },
}
pub fn read_public_config(path: &Path) -> Result<Config, (ConfigError, String)> {
    let text = fs::read_to_string(path).er(|| ConfigError::unreadable(path))?;
    if text.trim().is_empty() {
        er_bail!(ConfigError::empty(path));
    }

    Ok(parse(&text))
}

#[derive(Er)]
pub struct UserError;
async fn insert_user(name: String) -> ErResult<u32, UserError> {
    Ok(0)
}
pub async fn create_user(name: String) -> Result<u32, UserError> {
    let user = insert_user(name).await.er_split_with(|(error, report)| {
        eprintln!("{report}");
        error
    })?;

    Ok(user)
}

#[derive(Er)]
pub struct OpenError;
fn open_file(path: &Path) -> ErResult<File, OpenError> {
    File::open(path).er(())
}
pub fn open(path: &Path) -> Result<File, (OpenError, String)> {
    open_file(path).er_split()
}

// examples.md: Reports from somewhere else

#[derive(Er)]
pub struct StartError;

#[derive(Er)]
pub enum AudioErr {
    Stopped { name: String },
}
async fn start_audio() -> Result<u8, (StartError, String)> {
    Ok(0)
}
pub async fn audio(name: &str) -> ErResult<u8, AudioErr> {
    let started = start_audio().await.er(|| AudioErr::stopped(name))?;
    Ok(started)
}

#[derive(Er)]
pub enum ClaimErr {
    Refused { id: u32 },
}
async fn claim(id: u32) -> Result<(), String> {
    Ok(())
}
pub async fn sync_reply(id: u32) -> ErResult<(), ClaimErr> {
    claim(id).await.er(|| ClaimErr::refused(id))?;
    Ok(())
}

#[derive(Er)]
pub struct ServerReply {
    pub body: String,
}
fn send_request() -> Result<(), ServerReply> {
    Ok(())
}

#[derive(Er)]
pub struct RequestErr(pub u32);
pub fn request(id: u32) -> ErResult<(), RequestErr> {
    send_request()
        .er_save_with("server", |err| &err.body)
        .er(id)?;
    Ok(())
}

// examples.md: Non errors (values), Panics, Nested results

#[derive(Er)]
pub struct StatusErr {
    pub status: u8,
}
pub fn check_device(result: Result<(), u8>) -> ErResult<(), StatusErr> {
    result.er_val(|v| v)
}

#[derive(Er)]
pub struct ReaderErr {
    pub name: String,
    pub panic: ErPanic,
}
fn load_config() -> Config {
    Config
}
pub fn read_thread(name: &str) -> ErResult<Config, ReaderErr> {
    let reader = thread::spawn(load_config);

    reader.join().er_val(|panic| (name, panic))
}

#[derive(Er)]
pub struct RowErr {
    pub id: u32,
    pub msg: &'static str,
}
async fn joined(id: u32) -> Result<ErResult<u8, LoadErr>, io::Error> {
    Ok(Ok(0))
}
pub async fn row(id: u32) -> ErResult<u8, RowErr> {
    let row = joined(id).await.er_flat().er((id, "load user"))?;
    Ok(row)
}

// examples.md: Bail / return

#[derive(Er)]
pub enum OpenLoadErr {
    Open { path: PathBuf },
}
fn cleanup(path: &Path) -> io::Result<()> {
    Ok(())
}
pub fn bail_cause(path: PathBuf) -> ErResult<(), OpenLoadErr> {
    match fs::read(&path) {
        Ok(_) => Ok(()),
        Err(error) => er_bail!(OpenLoadErr::open(&path), error),
    }
}
pub fn bail_keep_tree(path: PathBuf) -> ErResult<(), OpenLoadErr> {
    match bail_cause(path.clone()) {
        Ok(()) => Ok(()),
        Err(error) => er_bail!(error, [cleanup(&path)]),
    }
}

#[derive(Er)]
pub enum FetchErr {
    Failed { url: String },
}
async fn fetch(url: &str) -> io::Result<Vec<u8>> {
    Ok(Vec::new())
}
pub fn body(url: &str) {
    let body = async {
        let data = match fetch(url).await {
            Ok(data) => data,
            Err(error) => er_bail!(FetchErr::failed(url), error),
        };

        ErOk(data.len())
    };
}

// examples.md: Snapshots

pub fn snapshots() -> ErResult<(), ReadPortErr> {
    if let Err(error) = read_port("fakenumber") {
        let snapshot = error.er_snapshot();
        drop(error);

        println!("{}", snapshot.er_report());

        for row in &snapshot.rows {
            match row {
                ErSnapshotRow::Error(entry) => println!("{}", entry.message),
                ErSnapshotRow::Saved { saved, .. } => println!("  {}", saved.title),
            }
        }
    }

    let result: Result<u16, ErSnapshot> = read_port("fakenumber").er_snapshot();
    let last_sync = read_port("85").er_snapshot().err();
    read_port("85").er(()).er_save("last sync", &last_sync)?;

    Ok(())
}

// examples.md: Tests, Other traits, Foreign callbacks, Formatting

pub fn the_best_test() -> ErTest {
    read_port("nope")?;
    Ok(())
}
pub fn rejects_words() -> ErTest {
    er_assert_err!(read_port("nope"), ReadPortErr);
    Ok(())
}

#[derive(Er)]
#[er(wrap(name = HandlerError))]
pub enum HandlerErr {
    NotFound,
    Internal,
}
fn lookup(name: &str) -> Option<String> {
    None
}
pub async fn handler(name: String) -> Result<String, HandlerError> {
    let value = lookup(&name).er(HandlerErr::not_found)?;
    Ok(value)
}

#[derive(Er)]
#[er(fmt = "invalid value kind {value:?} @ {location}")]
pub struct ValueKindErr {
    pub value: String,
    #[er(src_location)]
    pub location: ErSrcLocation,
}
pub fn column_result(value: &str) -> Result<u8, Box<dyn std::error::Error + Send + Sync>> {
    value
        .parse()
        .ok()
        .ok_or_else(|| ValueKindErr::new(value).into())
}

#[derive(Er)]
pub struct ReadKindErr(pub i64);
fn query_row(id: i64) -> io::Result<u8> {
    Ok(0)
}
pub fn read_kind(id: i64) -> ErResult<u8, ReadKindErr> {
    query_row(id).er(id)
}

#[derive(Er)]
#[er(fmt_display = "Couldn't connect to {host} on port {port}")]
pub struct FormattedErr {
    pub host: String,
    pub port: u16,
}
pub fn formatted() {
    let err = FormattedErr::new("ComputerKatten", 85);
    println!("{err}");
    println!("{err:?}");
}

// good-and-bad.md: the Good halves

#[derive(Er)]
pub struct IncorrectPortErr {
    pub msg: &'static str,
    pub port: u16,
}
pub fn incorrect_port(port: u16) -> ErResult<(), IncorrectPortErr> {
    er_bail!(("Incorrect port", port));
}

#[derive(Er)]
pub enum ServeErr {
    Failed { op: u32 },
}
fn run(op: u32) -> io::Result<()> {
    Ok(())
}
fn post(op: u32) -> io::Result<()> {
    Ok(())
}
pub fn serve(op: u32) -> ErResult<(), ServeErr> {
    if let Err(failure) = run(op) {
        er_bail!(ServeErr::failed(op), [failure, post(op)]);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pressure {
    Capacity,
    Failed,
}

#[derive(Er)]
pub struct PackErr {
    pub pressure: Pressure,
}
fn pack(frame: &[u8]) -> ErResult<(), PackErr> {
    Ok(())
}

#[derive(Er)]
pub struct SendErr {
    pub peer: u32,
    pub pressure: Pressure,
}
pub fn send(peer: u32, frame: &[u8]) -> ErResult<(), SendErr> {
    pack(frame).er_with(|err| (peer, err.pressure))?;
    Ok(())
}

fn load_file(path: &Path) -> io::Result<File> {
    File::open(path)
}
pub fn startup(path: &Path, input: Option<u8>) -> ErResult<File, LoadErr> {
    let config = read_config(path).er(LoadErr::config)?;
    let mode = input.er(LoadErr::missing)?;

    let file = match load_file(path) {
        Ok(file) => file,
        Err(error) => er_bail!(LoadErr::open(&path), error),
    };

    Ok(file)
}

#[derive(Er)]
pub enum PlayErr {
    Closed { id: u32 },
}
pub fn play(device: &Device, id: u32) -> ErResult<(), PlayErr> {
    device.opened.as_ref().er(|| PlayErr::closed(id))?;
    Ok(())
}

#[derive(Debug)]
pub struct Iced;

#[derive(Er)]
pub enum PaintErr {
    Validate { iced: Iced },
}
fn validate_image() -> Result<(), Iced> {
    Ok(())
}
pub fn paint() -> ErResult<(), PaintErr> {
    validate_image().er_val(|iced| PaintErr::validate(iced))?;
    Ok(())
}

#[derive(Er)]
pub enum OwnerErr {
    Capacity,
    Exhausted,
    Failed,
}
fn publish_bytes(bytes: usize) -> ErResult<(), OwnerErr> {
    Ok(())
}

#[derive(Er)]
pub enum SourceErr {
    Capacity,
    Failed { bytes: usize },
}
pub fn publish(bytes: usize) -> ErResult<(), SourceErr> {
    publish_bytes(bytes).er_with(|err| match err {
        OwnerErr::Capacity | OwnerErr::Exhausted => SourceErr::Capacity,
        OwnerErr::Failed => SourceErr::failed(bytes),
    })?;
    Ok(())
}

#[derive(Er)]
pub enum MicErr {
    Busy,
    Failed,
}
pub fn status(error: ErTree<MicErr>) -> String {
    if let MicErr::Busy = error.top {
        return String::from("retry later");
    }

    error.er_report()
}

#[derive(Er)]
pub struct LoadConfigErr {
    pub path: PathBuf,
}
pub fn load_port_config(path: &Path) -> ErResult<u16, LoadConfigErr> {
    let text = fs::read_to_string(path).er(path)?;
    parse_port(&text).er(path)
}

#[derive(Er)]
pub struct ParsePortErr {
    pub text: String,
}
pub fn parse_port(text: &str) -> ErResult<u16, ParsePortErr> {
    text.trim().parse().er(text)
}

#[derive(Er)]
pub struct RevokedErr;

#[derive(Er)]
pub enum WriteErr {
    DifferentExisting(String),
    Revoked,
}
fn write(path: &Path, text: &str) -> ErResult<(), WriteErr> {
    er_bail!(WriteErr::Revoked.er_add(RevokedErr))
}
fn save(path: &Path) -> ErResult<(), WriteErr> {
    Ok(())
}
pub fn which_error(path: &Path, revoked_path: &Path) -> ErTest {
    er_assert_err!(write(path, "x"), WriteErr::DifferentExisting(_));
    let error = er_assert_err!(write(revoked_path, "x"));
    assert!(error.er_contains::<RevokedErr>());
    save(path)?;
    Ok(())
}

fn main() {}
