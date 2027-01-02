# Examples / Patterns

All examples use `use er::*;` (or `use er::prelude::*;` for clippy pedantic).

`#[derive(Er)]` implements `Error`, `Display`, `Debug` and helpers.

## TLDR

For an empty struct like `ReadPortErr` it's just `.er(())`. Otherwise pass the fields in order, `.er(path)` or `.er((path, msg))` for 2+ fields.

`Copy` values/references (like `&Path`, `&str`, or `&path` if you own it) you can write without a closure, even for `PathBuf` and `String` fields (they only get converted on fails). Numbers have to be the exact type, so a `u32` for a `u64` field is `.er(u64::from(id))`.

For owned/non-`Copy` values or a lookup like `user.name()` use a closure: `.er(|_| path)` or `.er(|_| (path, user.name()))` (only runs on fails). To read the error use `.er_with(|err| (path, err.kind()))`.

Enums: variants like: `.er(|| ModeErr::variant_name(arg1))`.

The type is inferred so just use the helpers(calls .into() for you etc)... But you can also manually write `.er(|| MyTypeErr { a, b })`.

Give each fallible function its own error type so `?` can't silently pass the same error all the way up without adding context.

Keep the cases your caller cares about! (the tree keeps the original errors underneath).

Don't specify the type everywhere, inference works. In a list or a chain you sometimes have to (see [Context on each sub error](#context-on-each-sub-error)).

```rust
// Put your error type directly above your function.
// You shouldn't use '#[er(fmt)]'
#[derive(Er)]
pub struct PortErr {
    pub input: String,
}

pub fn port(input: &str) -> ErResult<u16, PortErr> {
    input.parse().er(input)
}

#[derive(Er)]
pub struct LoadPortErr {
    // Keep your data away from your msg (we have types in rust, don't pack stuff into a String)
    pub path: PathBuf,
    pub msg: &'static str,
}

pub fn load_port(path: &Path) -> ErResult<u16, LoadPortErr> {
    // Values directly, no .as_ref()/.as_str().
    let text = fs::read_to_string(path).er((path, "can't read port file"))?;
    let input = text.trim();

    if input.is_empty() {
        er_bail!((path, "no port given"));
    }

    port(input).er((path, "invalid port"))
}
```

## Empty struct

If the name and location are enough:

```rust
#[derive(Er)]
pub struct ReadPortErr;

pub fn read_port(input: &str) -> ErResult<u16, ReadPortErr> {
    input.parse().er(())
}
```

## Data struct

Keep the stuff the caller cares about:

```rust
#[derive(Er)]
pub struct ReadFileErr { // or `ReadFileErr(pub PathBuf)`
    pub path: PathBuf,
}

pub fn read_file(path: &Path) -> ErResult<String, ReadFileErr> {
    fs::read_to_string(path).er(path)
}
```

## Enum

Variants have their own constructors:

```rust
#[derive(Er)]
pub enum ModeErr {
    Missing,
    Unknown { input: String },
}

pub fn read_mode(input: Option<&str>) -> ErResult<&str, ModeErr> {
    // Even on options (like .ok_or_else())
    let mode = input.er(ModeErr::missing)?;

    if mode != "haandbold" {
        er_bail!(ModeErr::unknown(mode));
    }

    Ok(mode)
}
```

If you keep writing the same `match` just to turn `PackErr::Capacity` into `SendErr::Capacity` etc, you can give both errors a `pressure: Pressure` field and just pass the little `Copy` enum along.

```rust
#[derive(Clone, Copy, ErFormat)]
pub enum Pressure {
    Capacity,
    Failed,
}

pack(frame).er_with(|err| (peer, err.pressure))?;
```

## Use the previous error

If you need something from the old error, `.er_with()` lets you look at it and still keep it in the tree. (`.er(|_| ..)` doesn't pass the error, so `.er(|err| err.status)` won't compile.)

```rust
#[derive(Er)]
pub struct SendErr {
    pub status: u16,
}

// Our new one, very realistic example
#[derive(Er)]
pub struct UploadErr {
    pub path: PathBuf,
    pub status: u16,
}

pub fn upload(path: &Path) -> ErResult<(), UploadErr> {
    // We assume send() returns ErResult<_, SendErr>
    send(path).er_with(|err| (path, err.status))
}
```

If it's non Copy (`String` or `PathBuf` etc) you can ofc always just clone. If you want to move something out without cloning (like `.take()` on an `Option`), use `.er_with_mut(|err| err.data.take())`.

There's also `.er_with_tree()` if you need something from the tree:

```rust
#[derive(Er)]
pub struct BackupErr {
    pub failed: Vec<PathBuf>,
}

pub fn backup(files: &[PathBuf]) -> ErResult<(), BackupErr> {
    // We assume upload_all() uses er_all!(), so every UploadErr is somewhere in the tree
    upload_all(files).er_with_tree(|tree| {
        tree.er_find_all::<UploadErr>()
            .map(|err| err.path.clone())
            .collect::<Vec<_>>()
    })
}
```

The thing that this has over map_err is that it makes you not accidentally nuke the tree. It's the operation that modifies the tree (not for giving it up at the end/consuming), so the compiler can help you.

## Same fields on every line / reusing context

You can make little helpers if you just want to have the same dynamic context (that changes at runtime), but you want a different message (or other things that can be different).

```rust
#[derive(Er)]
pub struct SyncErr {
    pub path: PathBuf,
    pub host: String,
    pub port: u16,
    pub msg: &'static str,
}

pub fn sync(path: &Path, host: &str, port: u16) -> ErResult<(), SyncErr> {
    let e = |msg| (path, host, port, msg);

    let data = read_file(path).er(e("read file"))?;
    if data.is_empty() {
        er_bail!(e("empty file"));
    }

    connect(host, port).er(e("connect"))?;
    upload(&data).er(e("upload"))?;

    Ok(())
}
```

Since those are `Copy` nothing is converted unless it fails, so you don't need a closure here (also works with `er_bail!` and `er_all!`).

If a field needs a lookup like `user.name()` or an enum variant, return a closure from `e` instead:

```rust
let user = &user;
let e = |msg| move |_| (path, user.name(), port, msg);

read_file(path).er(e("read file"))?;
connect(host, port).er(e("connect"))?;
```

Or for an enum:

```rust
let e = |msg| move || UploadErr::failed(path, host, msg);

let data = read_file(path).er(e("read file"))?;
if data.is_empty() {
    er_bail!(UploadErr::empty(path));
}

upload(&data).er(e("upload"))?;
```

## Print report

If you want to keep the tree, you can call `.er_report()` (if you want to pass it on at a public boundary, check out the `er_split()` part).

```rust
if let Err(error) = read_port("fakenumber") {
    eprintln!("{}", error.er_report());
}

// Yolo unwrap or `.er_expect("bad port")`
let port = read_port("85").er_unwrap();
```

If you want to give up the error, this also works.

```rust
let result: Result<u16, String> = read_port("85").er_report();
```

`read_port()` already did the `.er(())`. On a plain `Result<_, io::Error>` there's no report yet, so you need `.er(..)` before `.er_report()` or `.er_split()`, like `fs::read_to_string(path).er::<ReadFileErr>(path).er_report()`.

For loggers with each line separately you can use `error.for_each_line(|line| log_line(line))`.

Your `main()` can return `ErMain` and use `.er(())?` even if every command in your CLI has its own error type.

```rust
pub fn main() -> ErMain {
    match command() {
        Command::Port(input) => println!("{}", read_port(&input).er(())?),
        Command::File(path) => print!("{}", read_file(&path).er(())?),
    }

    Ok(())
}
```

You get the whole report on stderr.

```text
$ show port nope
Error: ReadPortErr @ src/main.rs:8:19
`- invalid digit found in string

$ show file missing85
Error: ReadFileErr { path: "missing85" } @ src/main.rs:17:30
`- No such file or directory (os error 2)
```

If your program picks its own exit status, return `ErMain<ExitCode>` and finish with `Ok(code)`.

```rust
pub fn main() -> ErMain<ExitCode> {
    let port = read_port("85").er(())?;

    if is_busy(port) {
        return Ok(ExitCode::from(2));
    }

    Ok(ExitCode::SUCCESS)
}
```

Or with your own error:

```rust
pub fn main() -> ErMain<(), ServerErr> {
    let port = read_port("85").er("port")?;

    start_server(port)?;
    Ok(())
}
```

### Browser worker

Your `#[wasm_bindgen]` function is pretty much `main()` here. You can throw the whole report as a JS error.

```rust
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn port(input: &str) -> Result<u16, JsError> {
    match read_port(input) {
        Ok(port) => Ok(port),
        Err(error) => Err(JsError::new(&error.er_report())),
    }
}
```

## Print top error

```rust
if let Err(error) = read_file(Path::new("missing85")) {
    eprintln!("{}", error.top);
    println!("File: {}", error.top.path.display());
}
```

```text
ReadFileErr { path: "missing85" }
File: missing85
```

## Helpers / Constructors

Use the return type to your advantage aka just pass fields to `.er()` in order and it handles the conversions if something fails:

```rust
#[derive(Er)]
pub struct ReadConfigErr {
    pub path: PathBuf,
    pub msg: String,
}

pub fn read_config(path: &Path) -> ErResult<String, ReadConfigErr> {
    fs::read_to_string(path).er((path, "load config"))
}
```

You don't need `ReadConfigErr::new(...)`, `path.to_path_buf()`, `String::from(...)`, or a turbofish since the return type already names `ReadConfigErr`. Same helpers work with `.er_with()` and `.er_val()`.

We don't have a path when we read the config from stdin. You can change the `path` field above to `Option<PathBuf>` and keep passing the `&Path` for files, just like with a `PathBuf`.

```rust
pub fn read_config(path: Option<&Path>) -> ErResult<String, ReadConfigErr> {
    match path {
        Some(path) => fs::read_to_string(path).er((path, "load config")),
        None => io::read_to_string(io::stdin()).er(|_| (None, "read stdin")),
    }
}
```

The `None` branch needs a closure since `Option<PathBuf>` isn't `Copy`.

### Default fields

If you put `#[er(default)]` (or `#[er(default = expr)]`) on fields at the end of a struct, you can leave them off in `.er(..)` / `er_bail!(..)` / `.er_with(..)`:

```rust
#[derive(Er)]
pub struct ReadErr {
    pub path: PathBuf,
    #[er(default)]
    pub attempts: u8,
    #[er(default = 85)]
    pub size: u64,
}

fs::read(path).er(path)?; // attempts is 0, size is 85
fs::read(path).er((path, 3))?; // size is 85
fs::read(path).er((path, 3, len))?;
```

The defaulted fields still print in reports, so if unrelated failures end up printing `found: None, expected: None`, those fields probably belong on a separate error type (or enum variant).

## Shared / References

Use `ErShared<T>` to keep the same data in multiple errors without copying it.

```rust
use std::{fs, path::PathBuf};

#[derive(Er)]
pub struct ReadSharedErr {
    pub path: ErShared<PathBuf>,
}

pub fn read_shared(path: PathBuf) -> ErResult<String, ReadSharedErr> {
    fs::read_to_string(&path).er(|_| path)
}

#[derive(Er)]
pub struct ReadMachineErr {
    pub path: ErShared<PathBuf>,
    pub machine: String,
}

pub fn read_machine(path: PathBuf, machine: &str) -> ErResult<String, ReadMachineErr> {
    read_shared(path).er_with(|err| (err.path.clone(), machine))
}
```

It's just Arc (Rc with `er-unsync`), don't wrap values in `ErShared::new(...)` before the call, just pass `path` (or `&path` if you only have a reference).

## Sharing / reusing errors

If you need to reuse/share a result/error, or put it in something that requires `Clone` (like a UI message enum in iced or a broadcast channel), freeze it with `.er_share()`:

```rust
#[derive(Clone)]
pub enum Message {
    Loaded(Result<Handle, ErSharedTree<LoadErr>>),
}

// sender: keeps the real tree, even if LoadErr isn't Clone
let msg = Message::Loaded(load(path).er_share());

// receiver: you can still put an ErSharedTree under a normal owned tree, just .er() it like always
fn on_loaded(result: Result<Handle, ErSharedTree<LoadErr>>) -> ErResult<Handle, ViewErr> {
    result.er(())
}
```

Or storing a failed init and attaching it to later calls:

```rust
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
```

`ErSharedTree` is `Clone` even when your errors aren't. Plug it under a new error with `.er()` and it works just like a normal tree underneath.

If you need `Debug` or you're leaving your crate, use `.er_split()` for `(MyError, String)` instead.

## Structs / enums inside your error (ErFormat)

For a struct or enum inside your error, `ErFormat` generates the same Display/Debug and constructors without `Error`.

```rust
#[derive(ErFormat)]
pub struct Connection {
    pub host: String,
    pub port: u16,
}

#[derive(Er)]
pub struct ConnectErr {
    pub connection: Connection,
}

let connection = Connection::new("ComputerKatten", 85);
let error = er_new!(ConnectErr::new(connection));

println!("{}", error.top);
```
```text
ConnectErr { connection: Connection { host: "ComputerKatten", port: 85 } }
```

## Collect / aggregate / er_all!()

Run everything. You get the values if all of it worked, or every error if it didn't.

Different error types are fine here. An error or tree you already have can be placed straight in the list, no need for `Err(...)`.

### Only top context

```rust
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
```

### Context on each sub error

With a few parsers in the list, `invalid digit found in string` doesn't tell us which input was bad. Let's put each input on its own error.

```rust
#[derive(Er)]
pub struct SubErr(pub String);

#[derive(Er)]
pub struct ConfigErr {
    pub path: PathBuf,
    pub port: String,
    pub enabled: String,
}

pub fn check_config(path: &Path, port: &str, enabled: &str) -> ErResult<(u16, bool, IpAddr), ConfigErr> {
    let top_err = (path, port, enabled);
    let host = read_file(path).er(top_err)?;

    er_all!(top_err, [
        port.parse::<u16>().er::<SubErr>(port),
        enabled.parse::<bool>().er::<SubErr>(enabled),
        host.trim().parse::<IpAddr>().er::<SubErr>(&host),
    ])
}
```

Rust knows the top err is a `ConfigErr` from your return type, but that tells us nothing about the sub errors in `er_all!`, they can all be different types.

Say you do `let parsed = port.parse::<u16>().er(|_| port);` and just put `parsed` in the list. You get `type annotations needed`, even when `SubErr` is the only error in your crate you can make from a `&str`. Rust could pick it, but then adding another one somewhere would break a file you didn't even touch.

This is where you'd use `.er::<SubErr>(port)` like above. Same deal with `.er_with::<UploadErr>(|err| (path, err.status))`, `.er_with_mut()`, `.er_with_tree()` and `.er_val()`.

In a chain it's the first one you have to name, even when rustc underlines the second:

```rust
port.parse::<u16>().er::<SubErr>(port).er(top_err)?;
```

When it's the macro itself that needs a type you can't turbofish it, so `er_new!(SubErr::new(port))` or `let error: ErTree<SubErr> = er_new!(port);`.

### A Vec or an iterator

Then you get a `Vec` back instead of a tuple:

```rust
pub fn read_ports(inputs: &[&str]) -> ErResult<Vec<u16>, ReadPortErr> {
    er_all!((), inputs.iter().map(|input| input.parse::<u16>()))
}
```

There's also `.er_collect_all(())` for collecting into something else (like a `HashMap`), and `.er_collect_until_err(())` which stops at the first error.

### Already collected errors

Say you already collected a `Vec` of failed checks and then `write_summary()` fails (a `?` would drop the earlier failures):

```rust
if let Err(error) = write_summary() {
    er_bail!(error.er("write summary"), failures);
}

er_all!("file checks failed", failures)?;
```

Call `.er()` on the write error and pass `failures` to `er_bail!`. With an empty `Vec`, `er_bail!` still bails while `er_all!` returns `Ok`.

## Try until one works / er_until_ok!()

Run this, if it fails run the next one, if that fails run the next one...

```rust
#[derive(Er)]
pub struct ReadTextErr {
    pub path: PathBuf,
    pub msg: &'static str,
}

#[derive(Er)]
pub struct LoadTextErr;

pub fn load_text(path: &Path, backup: &Path) -> ErResult<String, LoadTextErr> {
    let (text, failed) = er_until_ok!((), [
        fs::read_to_string(path).er::<ReadTextErr>((path, "main config")),
        fs::read_to_string(backup).er::<ReadTextErr>((backup, "backup")),
    ])?;

    if let Some(failed) = failed {
        eprintln!("Using the backup\n{}", failed.er_report());
    }

    Ok(text)
}
```

The backup is only read when the first call fails, and then `failed` tells you why (you want to know your config is broken even when the backup saved you). You can write `(text, _)` if you really don't care.

And when nothing works:

```text
LoadTextErr @ src/main.rs:14:26
|- ReadTextErr { path: "config.toml", msg: "main config" } @ src/main.rs:15:34
|  `- No such file or directory (os error 2)
`- ReadTextErr { path: "backup.toml", msg: "backup" } @ src/main.rs:16:36
   `- No such file or directory (os error 2)
```

It doesn't look at what went wrong, it just tries the next one. You can just do a normal `match` on your error when that matters (like only using the backup when the file is missing).

`nvenc::open(fps)` returns `Ok(None)` when you don't have that GPU. To make `None` fall through to the next option, flatten it and add an error:

```rust
#[derive(Er)]
pub struct GpuErr(pub &'static str);

#[derive(Er)]
pub struct OpenEncoderErr {
    pub fps: u32,
}

pub fn open_encoder(fps: u32) -> ErResult<Encoder, OpenEncoderErr> {
    let (encoder, _) = er_until_ok!(fps, [
        #[cfg(feature = "nvenc")]
        nvenc::open(fps).er_flat().er::<GpuErr>("nvenc"),
        vaapi::open(fps).er_flat().er::<GpuErr>("vaapi"),
    ])?;

    Ok(encoder)
}
```

You can also pass a `Vec`, but by the time you've made `vec![read_file(path), read_file(backup)]` you've already read both files. With an iterator like this we stop at the first server that answers.

```rust
#[derive(Er)]
pub struct ConnectErr;

pub fn connect(servers: &[Server]) -> ErResult<Connection, ConnectErr> {
    let (connection, _) = er_until_ok!((), servers.iter().map(Server::connect))?;
    Ok(connection)
}
```

You can't `.await` inside of `.map()`, so for async you have to write the loop yourself:

```rust
let mut failures = Vec::new();
for server in servers {
    match server.connect().await {
        Ok(connection) => return Ok(connection),
        Err(error) => failures.push(error),
    }
}

er_bail!((), failures)
```

If they're different types, create the error before the loop with `let mut error = er_new!(ConnectErr);` and add each failure with `error = error.er_add(failure)`.

## Add errors / er_add!()

You can bunch up errors over time with `.er_add()`, it keeps the same top error and adds more sub errors.

You can also start straight from a plain error and add whatever else went wrong (like a failed rollback):

```rust
let error = ImportErr::rejected(path).er_add(rollback_import());

er_bail!(error);
```

To add a bunch of different error types to a tree you already have, use `er_add!` (or `er_bail!` to return right away). It skips the `Ok`s so you can just give it the whole Result.

```rust
let error = er_add!(error, [fs::remove_file(path), session.close()]);
```

### Cleanup

We still have to close the session if listing the files fails. A `?` on `list_files()` skips the close, and a `?` on `close()` loses the listing error if both fail.

`er_all!` runs both and keeps whatever failed.

```rust
#[derive(Er)]
pub struct FilesErr;

pub fn files(session: Session) -> ErResult<Vec<PathBuf>, FilesErr> {
    let (files, ()) = er_all!((), [session.list_files(), session.close()])?;

    Ok(files)
}
```

```text
FilesErr @ src/main.rs:19:23
|- connection reset @ src/main.rs:19:36
`- timed out @ src/main.rs:19:58
```

## Find original error

`.er_find()` also checks `source()`, with `.er_find_all()` you get every match and `.er_contains()` checks if a type is in there.

```rust
if let Err(error) = load_text(Path::new("config.toml"), Path::new("backup.toml")) {
    if let Some(source) = error.er_find::<io::Error>() {
        println!("{:?}", source.kind());
    }

    for failed in error.er_find_all::<ReadTextErr>() {
        println!("{}", failed.path.display());
    }
}
```

Searching is mostly for tests or debugging. If your code actually branches on an error (retry, fallback, etc.), carry that case up with `.er_with()` so the compiler checks it instead (see [good-and-bad.md][overusing-er-find]).

## Public error

When you (as a library) want to give your consumer an error, don't give them an `ErTree`, give them a boring normal error (with `#[derive(Er)]`) and hand the report out next to it with `.er_split()`:

```rust
#[derive(Er)]
pub enum PortError {
    Missing,
    // You can just use the normal formatting, just showing er format here if you prefer that style for public / boundary errors.
    #[er(fmt = "Not a port: {input}")]
    InvalidPort { input: String },
}

pub fn read_port(input: &str) -> Result<u16, (PortError, String)> {
    input.parse().er(|| PortError::invalid_port(input)).er_split()
}

// Consumer does not need/depend on er by you exposing your type
if let Err((PortError::InvalidPort { input }, report)) = read_port("nope") {
    eprintln!("Fix the port in your config: {input}\n{report}");
}
```

I recommend using namings for internal/public errors like: `Err`(internal)/`Error`(public).

If you don't have a `Result` you can just do `er_new!(PortError::Missing).er_split()`. To keep the reason underneath you can do `EmptyConfigErr.er(PortError::missing).er_split()`.

You can call `.er()` on an error like that, even on a library's `(error, report)` you already matched out (or pass it directly in an `er_all!` or `er_bail!` list).

If your function returns `Result<_, (MyError, String)>` (or just `ErSplit<_, MyError>`), `?` and `er_bail!` split automatically so you don't need to call `.er_split()`:

```rust
pub fn read_config(path: &Path) -> Result<Config, (ConfigError, String)> {
    let text = fs::read_to_string(path).er(|| ConfigError::unreadable(path))?;
    if text.trim().is_empty() {
        er_bail!(ConfigError::empty(path));
    }

    Ok(parse(&text))
}
```

For an API or service where you want to log the full report yourself and only hand back the public error you can use `.er_split_with(...)`:

```rust
// We assume insert_user() returns ErResult<User, UserError>
async fn create_user(Json(user): Json<NewUser>) -> Result<Json<User>, UserError> {
    let user = insert_user(user).await.er_split_with(|(error, report)| {
        error!("{report}");
        error
    })?;

    Ok(Json(user))
}
```

If a caller without `er` uses your lib they can log the report and still use `?` like this (with `er` you never use `map_err`, you just call `.er()` on the pair):

```rust
save().map_err(|(err, report)| {
    tracing::error!("Save failed:\n{report}");
    err
})?;
```

## Libraries that run your user's code

If you only give your lib user's error back a simple `E` is fine:

```rust
pub fn run<T, E>(job: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    job()
}
```

If you want your own error on top, `E: Error` does not work with `ErResult`, `(MyError, String)` and anyhow. You can use `er_lib_callback!` (no er in your public functions):

```rust
er_lib_callback! { pub trait JobError; }

#[derive(Er)]
pub struct RunError {
    pub name: String,
}

// The report shows their line, not yours
#[track_caller]
pub fn run_job<T, E: JobError<Kind>, Kind>(
    name: &str,
    job: impl FnOnce() -> Result<T, E>,
) -> Result<T, (RunError, String)> {
    JobError::user_report(job()).er(name).er_split()
}
```

`JobError::user_report(..)` is the normal `.er_report()`, but for an error you don't know yet. Just copy `Kind`, you never use it. Rust needs it to tell a normal error from a pair.

Your users can then write normal stuff:

```rust
fn read_port() -> io::Result<String> {
    fs::read_to_string("port.txt")
}

#[derive(Er)]
pub struct SaveErr {
    pub path: PathBuf,
}

fn save() -> ErResult<(), SaveErr> {
    let path = Path::new("/nope/out.txt");
    fs::write(path, "data").er(path)
}

if let Err((_, report)) = run_job("read port", read_port) {
    eprintln!("{report}");
}

if let Err((_, report)) = run_job("save", save) {
    eprintln!("{report}");
}
```

```text
RunError { name: "read port" } @ src/main.rs:18:27
`- No such file or directory (os error 2)

RunError { name: "save" } @ src/main.rs:22:27
`- SaveErr { path: "/nope/out.txt" } @ src/main.rs:15:29
   `- No such file or directory (os error 2)
```

If a closure with `?` needs a type you can do `|| -> io::Result<_> { .. }` or pass a function by name.

If they return a pair you only see the `String`, so they should make it with `.er_split()`.

With async you still want the line where they called you, and `#[track_caller]` does nothing on an `async fn`. You should do `Location::caller()` in a normal function first and give it to `.er_at()`:

```rust
use std::panic::Location;

#[track_caller]
pub fn run_async<T, E: JobError<Kind>, Kind>(
    name: &str,
    job: impl Future<Output = Result<T, E>>,
) -> impl Future<Output = Result<T, (RunError, String)>> {
    let caller = Location::caller();

    async move {
        JobError::user_report(job.await).er(name).er_at(caller).er_split()
    }
}
```

If they need to match on their own error you can just give it back:

```rust
pub fn start_job<T, E: JobError<Kind>, Kind>(
    job: impl FnOnce() -> Result<T, E>,
) -> Result<T, (E::Err, String)> {
    JobError::user_split(job())
}

if let Err((SaveErr { path }, report)) = start_job(save) {
    eprintln!("Pick another folder than {}\n{report}", path.display());
}
```

## Reports from somewhere else

Say a library returns `(StartError, String)` (or `(StartError, Option<String>)`). Add what you were doing and Er saves their report under it.

```rust
let started = audio::start(setup).await.er(|| AudioErr::stopped(name))?;
```

```text
AudioErr::Stopped { name: "speaker" } @ src/audio.rs:88:31
`- audio startup failed
   `- audio::StartError [saved]
        audio startup failed for speaker
        OpenErr { path: "app.db" } @ src/device.rs:39:10
        `- disk full
```

This also works when all you have is a `Result<T, String>`, like a report from a server or another process (send `.er_report()` if the receiver only needs the report, or `.er_split()` if it needs to match on the error type):

```rust
claim(id).await.er(|| ClaimErr::refused(id))?;
```

If their report is in a field (or a server's response body), you can manually save it with `.er_save_with()`:

```rust
client.send(request).er_save_with("server", |err| &err.body).er(id)?;
```

For multiline text (like stderr from a command or a log), attach it with `.er_save()` instead of a `String` field (which Debug-prints on one line full of `\n`):

```rust
let output = Command::new(program).output().er(|| RunErr::launch(program))?;
if !output.status.success() {
    let stderr = String::from_utf8_lossy(&output.stderr);
    er_bail!(RunErr::exit(program, output.status.code()).er_save("stderr", stderr));
}
```

```text
RunErr::Exit { program: "./probe", code: Some(1) } @ src/main.rs:25:5
`- stderr [saved]
     invalid input
     missing file name
```

## Non errors (`JsValue`, `Err(85)`)

Never use `.er_val()` on a tree, you nuke it! This makes a new `ErTree`.

For values that don't implement `Error` like `Err(85)`, put the data in your own error:

```rust
#[derive(Er)]
pub struct DeviceErr {
    pub status: u8,
}

pub fn check_device(result: Result<(), u8>) -> ErResult<(), DeviceErr> {
    result.er_val(|v| v)
}
```

Same when the error comes with something you don't need, like `rusqlite` giving you the connection back:

```rust
db.close().er_val::<rusqlite::Error>(|(_, error)| error).er(())?;
```

If a value needs conversion logic, give the field its own type with a `From` impl and let `.er_val()` convert it for you instead of wrapping it in a fake error.

Here's `JsValue` as data on our error:

```rust
use js_sys::Reflect;
use std::fmt;
use wasm_bindgen::JsValue;

// First we make our own type, remember this is NOT an error
#[derive(ErFormat)]
#[er(fmt = Self::text)]
pub struct JsData {
    pub message: String,
    pub stack: Option<String>,
}
impl JsData {
    fn text(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.stack {
            Some(stack) => {
                // Chrome includes the message in the stack, Firefox doesn't
                let top = stack.split("\n    at ").next();
                if top.is_some_and(|top| !top.ends_with(&self.message)) {
                    writeln!(f, "{}", self.message)?;
                }

                f.write_str(stack)
            }
            None => f.write_str(&self.message),
        }
    }
}
impl From<JsValue> for JsData {
    fn from(value: JsValue) -> Self {
        let text = |field: &str| {
            Reflect::get(&value, &field.into())
                .ok()
                .and_then(|value| value.as_string())
        };

        Self {
            message: value
                .as_string()
                .or_else(|| text("message"))
                .unwrap_or_else(|| format!("{value:?}")),
            stack: text("stack"),
        }
    }
}

// Now we make the error and just include the data
#[derive(Er)]
pub struct ConnectErr {
    pub server: String,
    pub details: JsData,
}

pub fn connect(server: &str, result: Result<(), JsValue>) -> ErResult<(), ConnectErr> {
    result.er_val(|v| (server, v))
}
```

No need for `JsData::from(v)` in the closure, the field converts it for you (also if it's an `Option<JsData>`).

If only some cases have that data, use an enum and put it on those variants.

## Big errors

Around four `String`s or `PathBuf`s clippy starts whining that your error is too big (`result_large_err`), but you can just put the tree in a `Box`. `?` and `er_bail!` still work like normal:

```rust
#[derive(Er)]
pub struct DeployErr {
    pub source: PathBuf,
    pub target: PathBuf,
    pub host: String,
    pub user: String,
}

pub fn deploy(source: &Path, target: &Path, host: &str, user: &str) -> Result<(), Box<ErTree<DeployErr>>> {
    let e = (source, target, host, user);

    let data = fs::read(source).er(e)?;
    fs::write(target, data).er(e)?;

    Ok(())
}
```

## Boxed errors

You can just use `.er(..)`. If the box isn't both `Send` and `Sync` er can only keep the text, so the report looks the same but `.er_find()` can't find those types anymore.

## Borrowed errors

Some libs can give you errors that borrow input (like `ParseError<'a>`) or which maybe isn't `Send`. You can use `.er_fix()`:

```rust
let config = parse(&text).er_fix(ParseError::into_owned).er(path)?;
```

If it just isn't `Send` you can box it, then you still get the text of everything below it:

```rust
let surface = Surface::new(&context, window).er_fix(Box::<dyn Error>::from).er(())?;
```

You can also use it to strip stuff you don't want in your reports, like the url in a reqwest error:

```rust
let response = client.get(url).send().await.er_fix(reqwest::Error::without_url).er(path)?;
```

Is this just map_err? Basically yes, but you can only use it on errors that have Display, which means you can't accidentally use it on an ErTree and nuke your report.

## Panics

`.er_panic(name)` is `.er(name)` for `.join()` and `catch_unwind`:

```rust
#[derive(Er)]
pub struct ReaderErr {
    pub name: String,
}

pub fn read(name: &str) -> ErResult<Config, ReaderErr> {
    let reader = thread::spawn(load_config);

    reader.join().er_panic(name)
}
```

```text
ReaderErr { name: "config" } @ src/config.rs:11:19
`- panicked: index 85 out of range
```

If `load_config` already returns an `ErResult<Config, ReaderErr>`, use `reader.join().er_panic(name).flatten()` so only a panic wraps with a new `ReaderErr`. If it returns another error type, `reader.join().er_panic(name)?.er(name)` covers both (don't use the `?` if you still have to clean up after the panic).

If you only have the panic, `panic.er_panic_text()` returns the text (`info.payload().er_panic_text()` in a panic hook).

## Nested results

`tokio::spawn(..).await` or a timeout returns a Result inside a Result. Instead of writing `.er()` twice, `.er_flat()` flattens them into one so whichever failed attaches under your error:

```rust
let row = tokio::spawn(load(id)).await.er_flat().er((id, "load user"))?;
```

Also works on `Result<Option<T>, E>` and `Option<Result<T, E>>`. Each call flattens one layer, so for `timeout` + `spawn` you call `.er_flat()` twice.

## Bail / return

For returning you can use `er_bail!(err)` (don't use `return Err(ErTree::from(err))`). Owned values like `Vec` or `String` work directly here, no `|_|` needed:

```rust
if path.is_empty() {
    er_bail!((path, "no file given"));
}

// With an existing error as the cause
Err(error) => er_bail!(LoadErr::open(&path), error),

// Keeping an existing tree and adding cleanup results below it
Err(error) => er_bail!(error, [cleanup(&path)]),
```

In an `async` block or closure where `er_bail!` can't infer the return type yet, end it with `ErOk(value)` (or `ErOk::<_, ReadErr>(value)`):

```rust
let body = async {
    let data = match fetch(url).await {
        Ok(data) => data,
        Err(error) => er_bail!(ReadErr::failed(url), error),
    };

    ErOk(data.len())
};
```

## Snapshots

Saves msgs and the tree structure for christmas or other special occasions (as strings, not the error types).

```rust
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
```

On a Result, `.er_snapshot()` saves Err and leaves Ok alone (and you can grab the top message with `.top()`):

```rust
let result: Result<u16, ErSnapshot> = read_port("fakenumber").er_snapshot();
```

You can also save an older snapshot onto a new error with `.er_save()` (like an earlier sync failure that left you offline):

```rust
let last_sync = sync(&db).await.er_snapshot().err();

reconnect(&server).er(()).er_save("last sync", &last_sync)?;
```

```text
ReconnectErr @ src/net.rs:21:17
|- connection refused
`- last sync [saved]
     SyncErr @ src/sync.rs:10:24
     `- database is locked
```

## Tests

If your test returns `ErTest` you can just use `?`. Ordinary errors and Er trees get `TestError` on top with the location of the `?` and keep the original errors below it:

```rust,ignore
#[test]
pub fn the_best_test() -> ErTest {
    read_port("nope")?;
    Ok(())
}
```
```text
Error: TestError @ tests/the_best_test.rs:12:5
`- ReadPortErr @ tests/the_best_test.rs:7:19
   `- invalid digit found in string
test the_best_test ... FAILED
```

`(Error, String)` pairs, Options, `Result<T, ()>` and `Box<dyn Error>` aren't errors to `?` etc so you gotta do `.er_test()?`:

```rust,ignore
// Returns (SettingsError, String)
let config = settings::load(path).er_test()?;

// Returns io::Error
let key = fs::read_to_string(&config.key_path)?;
```

Test helper functions should return normal error types (not `ErTest`), since `?` passes an `ErTest` error through without adding context (only a helper with `er_assert_err!` in it has to return `ErTest`).

When a test expects a failure you can use `er_assert_err!`. It fails on Ok or the wrong error and prints the whole report so you see what you got instead:

```rust
#[test]
pub fn rejects_words() -> ErTest {
    er_assert_err!(read_port("nope"), ReadPortErr);
    Ok(())
}
```

If you want to inspect the error yourself you can do `let error = er_assert_err!(load(path));` since you get the error back.

## Other traits

If you need to implement another crate's trait (like Axum's `IntoResponse`) on the whole tree, you can use `#[er(wrap)]` so you own the type:

```rust
#[derive(Er)]
#[er(wrap(name = HandlerError))] // Defaults to HandlerErrWrap without name
pub enum HandlerErr {
    NotFound,
    Internal,
}

pub async fn handler(Path(name): Path<String>) -> Result<String, HandlerError> {
    let value = lookup(&name).er(HandlerErr::not_found)?;
    Ok(value)
}
```

If you use `?` the tree will be in `HandlerError`, `IntoResponse` can match `self.tree.top`, and callers can keep using `.er(())` on it like always. See [macros.md#wrap][er-wrap] for the full Axum example and `std_error` (which you almost never need).

## Foreign callbacks

When a foreign callback like SQLite's `FromSql` wants an ordinary error instead of a tree, put the bad value on your error and add `#[er(src_location)]` to capture the line:

```rust
#[derive(Er)]
#[er(fmt = "invalid value kind {value:?} @ {location}")]
pub struct ValueKindErr {
    pub value: String,
    #[er(src_location)]
    pub location: ErSrcLocation,
}

impl FromSql for ValueKind {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let value = value.as_str()?;

        Self::from_name(value)
            .ok_or_else(|| FromSqlError::other(ValueKindErr::new(value)))
    }
}
```

`new(value)` fills in `location` with the line you called it from, you don't pass it yourself.

Then the caller just uses `.er()` like normal:

```rust
#[derive(Er)]
pub struct ReadKindErr(pub i64);

pub fn read_kind(db: &Connection, id: i64) -> ErResult<ValueKind, ReadKindErr> {
    db.query_row("SELECT kind FROM items WHERE id = ?1", [id], |row| row.get(0))
        .er(id)
}
```

## Stack traces

With the `stack_traces` feature which needs `std`, you can add `.er_save("stack trace", Backtrace::force_capture)` where you want to capture the stack.

```rust
use std::backtrace::Backtrace;

pub fn read_port(input: &str) -> ErResult<u16, ReadPortErr> {
    input.parse().er(()).er_save("stack trace", Backtrace::force_capture)
}

if let Err(error) = read_port("fakenumber") {
    eprintln!("{}", error.er_report());
}
```

They follow the tree as you add context or aggregate it and print under the error you saved them on (no env variables needed).

## Formatting your types

The default output shows your type and its fields. You can give Display a different message while Debug keeps the full struct view:

```rust
#[derive(Er)]
#[er(fmt_display = "Couldn't connect to {host} on port {port}")]
pub struct ConnectErr {
    pub host: String,
    pub port: u16,
}

let err = ConnectErr::new("ComputerKatten", 85);
println!("{err}");
println!("{err:?}");
```

```text
Couldn't connect to ComputerKatten on port 85
ConnectErr { host: "ComputerKatten", port: 85 }
```

Reports print `Display`, so include any field you need when debugging there as well.

See [macros.md][er-macros] for `fmt`, `fmt_debug`, `fmt_display_alt`, `fmt_skip`, `fmt_censor` and custom formatting functions.

## Explicit imports

I prefer `use er::*;` (there's a reason nothing is just called `Result`), or `use er::prelude::*;` for clippy pedantic. If you want to import the traits individually:

```rust
use er::{
    Er, ErResult, er_all, er_bail,
    ErContextExt as _,      // result.er(..), option.er(..)
    ErErrorContextExt as _, // error.er(..) after matching Err(error)
    ErResultExt as _,       // result.er_with(..), result.er_save_with(..)
    ErPresentationExt as _, // .er_report(), .er_split(), .er_share() on an ErResult
    ErSaveExt as _,         // error.er_save(..)
    ErResultSaveExt as _,   // result.er_save(..)
};
```

## Bigger example

For a full example combining foreign errors, custom rules, `.er_with()`, matching on `.top` and a public boundary (compared against other error crates), see [the tricky comparison](https://github.com/Viterkim/er/blob/main/er/docs/tricky-error-comparison.md#er-0142-1).

[overusing-er-find]: good-and-bad.md#overusing-er_find
[er-wrap]: macros.md#wrap
[er-macros]: macros.md
