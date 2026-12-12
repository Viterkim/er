# Examples / Patterns

All examples use `use er::*;`

`#[derive(Er)]` implements `Error`, `Display`, `Debug` and helpers.

## TLDR

Structs: `.er(())`, `.er(path)` and `.er((port, enabled))` for 2+ fields.

Enums: variants like: `.er(|| ModeErr::variant_name(arg1))`.

Copy values/references (like `&Path`) you can write without a closure (they only get converted on fails).

For values that aren't `Copy` or a lookup like `user.name()`, use a closure: `.er(|_| (a, b))` or `.er(|_| (path, user.name()))`.

The type is infered so just use the helpers(calls .into() for you etc)... But you can also manually write `.er(|| MyTypeErr { a, b })`.

Give each fallible function its own error type so `?` can't silently pass the same error all the way up without adding context. 

Keep the cases your caller cares about! (the tree keeps the original errors underneath).

Don't specify the type everywhere, inference works.

On things like Option<> you don't have to use Some(v)/.into().

```rust
// Put your error type directly above your function.
// You shouldn't use '#[er(fmt)]'
#[derive(Er)]
pub struct MyFuncErr;

pub fn my_func() -> ErResult<(), MyFuncErr> {
    something_else().er(())
}

#[derive(Er)]
pub struct MyOtherErr {
    // Keep your data away from your msg (we have types in rust, don't pack stuff into a String)
    pub path: PathBuf, 
    pub msg: &'static str,
}

pub fn other_func(path: &str) -> ErResult<(), MyOtherErr> {
    // Values directly, no .as_ref()/.as_str(), and Option<T> without Some().
    if path.is_empty() {
        er_bail!((path, "no file given"));
    }
    my_func().er((path, "some cool msg"))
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

Variants get their own constructors:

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

When most failures in an enum use the same variant, put `#[er(default)]` on it so you don't have to write the variant name on every `.er(..)` or `er_bail!(..)`:

```rust
#[derive(Er)]
pub enum EncodeErr {
    #[er(default)]
    Failed(&'static str),
    TooLarge { bytes: usize, limit: usize },
}

validate(msg).er("invalid message")?;
```

## Use the previous error

If you need something from the old error, `.er_with()` lets you look at it and still keep it in the tree.

```rust
#[derive(Er)]
pub struct DeviceErr {
    pub code: u8,
}

// Our new one, very realistic example
#[derive(Er)]
pub struct AnalyzeErr {
    pub code: u8,
}

pub fn analyze() -> ErResult<(), AnalyzeErr> {
    // We assume read_device() returns ErResult<_, DeviceErr>
    read_device().er_with(|err| err.code)?;
    Ok(())
}
```

If it's non Copy (`String` or `PathBuf` etc) you can ofc always just clone. If you want to move something out without cloning (like `.take()` on an `Option`), use `.er_with_mut(|err| err.data.take())`.

There's also `.er_with_tree()` if you need something from the tree:

```rust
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
```

The thing that this has over map_err is that it makes you not accidentally nuke the tree. It's the operation that modifies the tree (not for giving it up at the end/consuming), so the compiler can help you.

## Reusing context / closures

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

Since those are `Copy` nothing gets converted unless it fails, so you don't need a closure here (works with `er_bail!` and `er_all!` too).

If a field needs a lookup like `user.name()` or an enum variant, return a closure from `e` instead:

```rust
let user = &user;
let e = |msg| move |_| (path, user.name(), port, msg);

read_file(path).er(e("read file"))?;
connect(host, port).er(e("connect"))?;
```

Or for an enum:

```rust
let e = |msg| move || SyncErr::failed(path, host, msg);

read_file(path).er(e("read file"))?;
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

For loggers with each line separately you can use `error.for_each_line(|line| log_line(line))?`.

Your `pub fn main()` can return `ErMain`. You use `.er(())?` like other unit Er errors (prints report).

```rust
pub fn main() -> ErMain {
    read_port("85").er(())?;
    Ok(())
}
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

## Print top error

```rust
if let Err(error) = read_file(Path::new("missing85")) {
    eprintln!("{}", error.top);
    println!("Missing: {}", error.top.path.display());
}
```

```text
ReadFileErr { path: "missing85" }
Missing: missing85
```

## Helpers / Constructors

Use the return type to your advantage aka just pass fields to `.er()` in order and it handles the conversions if something fails:

```rust
#[derive(Er)]
pub struct ReadConfigErr {
    pub path: PathBuf,
    pub action: String,
}
pub fn read_config(path: &Path) -> ErResult<String, ReadConfigErr> {
    fs::read_to_string(path).er((path, "load config"))
}
```

You don't need `ReadConfigErr::new(...)`, `path.to_path_buf()`, `String::from(...)`, or a turbofish since the return type already names `ReadConfigErr`. Same helpers work with `.er_with()` and `.er_val()`.

Copy values like `&Path` or `&str` go straight in and only convert on failure. For values that aren't `Copy` or lookups like `user.name()`, use a closure `.er(|_| (a, b))` so they only run on failure.

You still get `new(...)` if you want to build it directly, or `.er(|| MyTypeErr { a, b })`.

You can pass values directly without `.as_ref()` or `.as_str()`, and `Option<T>` fields take `T` without `Some(...)`.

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

## Shared / References

Use `ErShared<T>` to keep the same data in multiple errors without copying it:

```rust
use std::{fs, path::PathBuf};

#[derive(Er)]
pub struct OneErr {
    pub path: ErShared<PathBuf>,
}

pub fn read_file(path: PathBuf) -> ErResult<String, OneErr> {
    fs::read_to_string(&path).er(|_| path)
}

#[derive(Er)]
pub struct TwoErr {
    pub path: ErShared<PathBuf>,
    pub machine: String,
}

pub fn read_config(path: PathBuf, machine: &str) -> ErResult<String, TwoErr> {
    read_file(path).er_with(|err| (err.path.clone(), machine))
}
```

It's just Arc/Rc depending on the platform, don't wrap values in `ErShared::new(...)` before the call, just pass `path` (or `&path` if you only have a reference).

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

## Non errors (ErFormat)

For a struct inside your error, `ErFormat` gives the same Display/Debug and constructors, but no `Error`.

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

## Collect values

`.er_collect()` keeps the oks and stops at the first error, adding context:

```rust
pub fn read_ports(inputs: &[&str]) -> ErResult<Vec<u16>, ReadPortErr> {
    inputs.iter().map(|input| input.parse()).er_collect(())
}
```

Use `.er_collect_all(())` to keep going and collect every error instead. If anything failed, the collected values get dropped.

## Collect / aggregate / er_all!()

Different error types are fine here. An error or tree you already have goes straight in the list, no need for `Err(...)`.

### Only parent context

```rust
#[derive(Er)]
pub struct ChecksErr {
    pub port: String,
    pub enabled: String,
}

pub fn check_inputs(port: &str, enabled: &str) -> ErResult<(), ChecksErr> {
    er_all!((port, enabled), [port.parse::<u16>(), enabled.parse::<bool>()])
}
```

### Context on each sub error

Making a type for the suberrors, and giving them context:

```rust
#[derive(Er)]
pub struct SubErr(pub String);

#[derive(Er)]
pub struct ConfigErr {
    pub path: PathBuf,
    pub port: String,
    pub enabled: String,
}

pub fn check_config(path: &Path, port: &str, enabled: &str) -> ErResult<(), ConfigErr> {
    let top_err = (path, port, enabled);
    let host = read_file(path).er(top_err)?;

    er_all!(top_err, [
        port.parse::<u16>().er(|| SubErr::new(port)),
        enabled.parse::<bool>().er(|| SubErr::new(enabled)),
        host.trim().parse::<IpAddr>().er(|| SubErr::new(&host)),
    ])
}
```

### Try things in order

Try each one, return the first that works, and put the failures in the list at the end:

```rust
#[derive(Er)]
pub struct OpenEncoderErr {
    pub fps: u32,
}

pub fn open_encoder(fps: u32) -> ErResult<Encoder, OpenEncoderErr> {
    // These return Ok(None) when there's no such GPU
    let nvenc = nvenc::open(fps);
    if let Ok(Some(encoder)) = nvenc {
        return Ok(encoder);
    }

    let vaapi = vaapi::open(fps);
    if let Ok(Some(encoder)) = vaapi {
        return Ok(encoder);
    }

    er_bail!(fps, [nvenc, vaapi])
}
```

With no GPU at all you just get `OpenEncoderErr` with nothing under it, the `Ok(None)`s are skipped. You can put `#[cfg(..)]` on list items like in an array: `er_bail!(fps, [#[cfg(feature = "nvenc")] nvenc, vaapi])`.

### In a loop

Collect the failures in a `Vec` and bail with it at the end:

```rust
#[derive(Er)]
pub struct ConnectErr;

pub fn connect(servers: &[Server]) -> ErResult<Connection, ConnectErr> {
    let mut failures = Vec::new();
    for server in servers {
        match server.connect() {
            Ok(connection) => return Ok(connection),
            Err(error) => failures.push(error),
        }
    }

    er_bail!((), failures)
}
```

If they're different types, create the error before the loop with `let mut error = er_new!(ConnectErr);` and add each failure with `error = error.er_add(failure)`.

## Collect / try / get the values / er_try!()

If you need the values `er_try!` gives them back as a tuple when everything succeeds.

```rust
pub fn read_inputs(port: &str, enabled: &str) -> ErResult<(u16, bool), ChecksErr> {
    let (port, enabled) = er_try!(
        (port, enabled),
        [port.parse::<u16>(), enabled.parse::<bool>()],
    )?;

    Ok((port, enabled))
}
```

It runs them in order and collects every failure, dropping the oks if any failed.

For an iterator of the same type you can use `.er_collect_all()`.

## Add errors / er_add!()

You can bunch up errors over time with `.er_add()`, it keeps the same parent and adds more sub errors.

```rust
use std::path::Path;

pub fn read_with_fallback(path: &Path, fallback: &Path) -> ErResult<String, ReadFileErr> {
    let first_error = match read_file(path) {
        Ok(text) => return Ok(text),
        Err(error) => error,
    };

    match read_file(fallback) {
        Ok(text) => Ok(text),
        Err(second_error) => Err(first_error.er_add(second_error)),
    }
}
```

If you have multiple errors and you want to add them to a previous one you can use `er_add!()` and they can even have different types (it drops `Ok`s and `None`s like `er_all!()`):

```rust
error = er_add!(error, [first_error, second_error]);
```

Use `er_bail!(error, [cleanup_result, second_error])` to add errors and return right away (or `er_new!` if you want the tree back):

```rust
er_bail!(error, [cleanup_result, second_error]);
```

You can also start straight from a plain error and add whatever else went wrong (like the rollback failing too):

```rust
let error = ImportErr::rejected(path).er_add(rollback_import());

er_bail!(error);
```

## Find original error

`.er_find()` also checks `source()`, `.er_find_all()` gets every match and `.er_contains()` checks if a type is in there.

```rust
if let Err(error) = read_file(Path::new("missing85")) {
    if let Some(source) = error.er_find::<io::Error>() {
        println!("{:?}", source.kind());
    }

    for failed in error.er_find_all::<ReadFileErr>() {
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
async fn create_user(Json(user): Json<NewUser>) -> Result<Json<User>, UserError> {
    let user = insert_user(user).await.er_split_with(|(error, report)| {
        error!("{report}");
        error
    })?;

    Ok(Json(user))
}
```

## Reports from somewhere else

Say a library gives you `(StartError, String)` (or `(StartError, Option<String>)`). Add what you were doing and Er saves their report under it.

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

This also works when all you have is a `Result<T, String>`, like a report you got back from a server:

```rust
claim(id).await.er(|| ClaimErr::refused(id))?;
```

If their report sits in a field (or a server's response body), you can manually save it with `.er_save_with()`:

```rust
client.send(request).er_save_with("server", |err| &err.body).er(id)?;
```

## Non errors (values)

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

If a value needs conversion logic, give the field its own type with a `From` impl and let `.er_val()` convert it for you instead of wrapping it in a fake error.

Here's `JsValue` as data on our error:

```rust
use js_sys::Reflect;
use wasm_bindgen::JsValue;

// First we make our own type, remember this is NOT an error
#[derive(ErFormat)]
pub struct JsData {
    pub message: String,
    pub stack: Option<String>,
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

If only some cases have that data, use an enum and put it on those variants.

## Borrowed errors

Some libs can give you errors that borrow input (like `ParseError<'a>`) or which maybe isn't `Send`. You can use `.er_fix()`:

```rust
let config = parse(&text).er_fix(ParseError::into_owned).er(path)?;
```

You can also use it to strip stuff you don't want in your reports, like the url in a reqwest error:

```rust
let response = client.get(url).send().await.er_fix(reqwest::Error::without_url).er(path)?;
```

Is this just map_err? Basically yes however it only takes errors that have Display which means you can't accidentally use it on an ErTree and nuke your report.

## Panics

Use `.er_val()` with an `ErPanic` field to grab the panic message from `.join()` or `catch_unwind`:

```rust
#[derive(Er)]
pub struct ReaderErr {
    pub name: String,
    pub panic: ErPanic,
}
pub fn read(name: &str) -> ErResult<Config, ReaderErr> {
    let reader = thread::spawn(load_config);

    reader.join().er_val(|panic| (name, panic))
}
```

```text
ReaderErr { name: "config", panic: Panic("index 85 out of range") } @ src/config.rs:12:19
```

## Nested results

`tokio::spawn(..).await` or a timeout hands you a Result inside a Result. Instead of writing `.er()` twice, `.er_flat()` flattens them into one so whichever failed goes under your error:

```rust
let row = tokio::spawn(load(id)).await.er_flat().er((id, "load user"))?;
```

Also works on `Result<Option<T>, E>` and `Option<Result<T, E>>`. Each call flattens one layer, so for `timeout` + `spawn` you call `.er_flat()` twice.

## Bail / return

For returning you can use `er_bail!(err)` (don't use `return Err(ErTree::from(err))`):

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

Test helper functions should return normal error types (not `ErTest`), since `?` passes an `ErTest` error through without adding context. For Options, `Result<T, ()>` and `(Error, String)` pairs you can use `.er_test()?`.

When a test expects a failure you can use `er_assert_err!`. It fails on Ok or the wrong error and prints the whole report so you see what you got instead:

```rust
#[test]
pub fn rejects_words() -> ErTest {
    er_assert_err!(read_port("nope"), ReadPortErr);
    Ok(())
}
```

If you want to inspect the error yourself you can do `let error = er_assert_err!(load(path));` since it gets returned.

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

See [macros.md][er-macros] for `fmt`, `fmt_debug`, `fmt_display_alt`, `fmt_skip`, `fmt_censor` and custom formatting functions.

## Bigger example

For a full example combining foreign errors, custom rules, `.er_with()`, matching on `.top` and a public boundary (compared against other error crates), see [the tricky comparison](https://github.com/Viterkim/er/blob/main/er/docs/tricky-error-comparison.md#er-0111-1).

[overusing-er-find]: good-and-bad.md#overusing-er_find
[er-wrap]: macros.md#wrap
[er-macros]: macros.md
