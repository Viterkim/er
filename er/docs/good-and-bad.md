# Good and bad (old habits die hard)

Pretty much all of these are the same habit: deciding stuff with text, helpers and searching instead of using types.

## We are not javascript, don't jam everything into a String

```rust
// Bad
#[derive(Er)]
pub struct PortErr {
    pub msg: String,
}

er_bail!(format!("Incorrect port: {port}"));

// Good
#[derive(Er)]
pub struct PortErr {
    pub msg: &'static str,
    pub port: u16,
}

er_bail!(("Incorrect port", port));
```

```text
PortErr { msg: "Incorrect port", port: 85 } @ src/main.rs:11:9
```

The display/debug already shows it nicely, forcing it all into a string gains nothing and now your caller has to parse `85` back out of a string if they need it. Keep the message static and put the values next to it, reaching for `format!` in an error usually means you're missing a field.

Same thing if you add a `detail: String` field just to print what failed:

```rust
// Bad, lost the io error
fs::read(path).map_err(|err| ReadErr::new(path, err.to_string()))?;

// Still bad, now "Permission denied" prints twice
fs::read(path).er_with(|err| (path, err.to_string()))?;

// Good, drop `detail`, the io error already prints underneath
fs::read(path).er(path)?;
```

Only use `.er_with()` when your code needs real data from the error (like `kind: ErrorKind` with `.er_with(|err| (path, err.kind()))`).

## You don't need a format

```rust
// Bad
#[derive(Er)]
#[er(fmt = "worker failed to start")]
pub struct StartErr {
    pub reason: StartReason,
    pub attempt: u32,
}

// Good
#[derive(Er)]
pub struct StartErr {
    pub reason: StartReason,
    pub attempt: u32,
}
```

```text
StartErr { reason: Refused, attempt: 3 } @ src/worker.rs:31:9
```

The type name and fields already say what happened. Adding `#[er(fmt = ..)]` usually just hides fields you actually need when something breaks (like `reason` above). When you do have a `msg` field, name the step (`"read config"`) or say what's wrong (`"dirty working tree"`).

## Never rebuild a tree with map_err or er_val

```rust
// Bad, nukes the whole tree underneath
read_device().map_err(|err| er_new!(AnalyzeErr::new(err.top.code)))
read_device().er_val(|err| err.top.code)

// Also bad, the t tree is gone (womp womp, sad sounds)
if let Err(t) = read_device() {
    er_bail!(AnalyzeErr::new(t.top.code));
}

// Good, your error on top and the original failure still below it
read_device().er_with(|err| err.code)
```

This is the #1 mistake from other report style error handling libs, you will one day accidentally nuke the tree, avoid map_err. And `.er_val()` is for stuff like `Err(85)`, it nukes a tree just as well.

Don't rebuild a tree from `t.top`. If a call already gave you an error, add onto it with `.er()` or `.er_with()` so you keep the original error, its location and everything below it.

If a foreign error can't be used (it borrows / isn't `Send`), you can use `.er_fix()`.

## When handling a failure also fails, keep both

```rust
// Bad, the failed reply replaces why we were replying
if let Err(failure) = run(op) {
    post(Reply::Failed(op)).er(|| ServeErr::failed(op))?;
}

// Good, both attach under the new error you return
if let Err(failure) = run(op) {
    er_bail!(ServeErr::failed(op), [failure, post(Reply::Failed(op))]);
}
```

```text
ServeErr::Failed { op: 7 } @ src/serve.rs:24:9
|- RunErr @ src/serve.rs:15:5
`- PostErr @ src/serve.rs:19:5
```

This is the tree nuke again with extra steps. With the bad one the report says the post failed and nobody knows what we were posting about. Both failures attach below your error and the list skips any `Ok` results. For a `Vec` of earlier failures, see [Already collected errors][er-collected].

## Don't lose the first error when you have a backup

```rust
// Bad, all you hear is that the backup is missing
read_file(path).or_else(|_| read_file(backup))

// Good, you get both (and `failed` if the backup saved you)
let (text, failed) = er_until_ok!((), [read_file(path), read_file(backup)])?;
```

## Don't repeat the same match at every layer

```rust
// Bad, every layer writes the same match again
pack(frame).er_with(|err| match err {
    PackErr::Capacity(_) => SendErr::capacity(peer),
    PackErr::Failed(_) => SendErr::failed(peer),
})?;

// Good, the case is a field and each layer passes it along
#[derive(Clone, Copy, ErFormat)]
pub enum Pressure {
    Capacity,
    Failed,
}

#[derive(Er)]
pub struct SendErr {
    pub peer: u32,
    pub pressure: Pressure,
}

pack(frame).er_with(|err| (peer, err.pressure))?;

// Only the code that does something about it matches
match error.top.pressure {
    Pressure::Capacity => slow_down(peer),
    Pressure::Failed => disconnect(peer),
}
```

Mapping another error into yours is fine one layer up, but if the same case has to travel through five layers, just store it in a small `Copy` enum and pass it along as a field. Every layer still adds its own stuff, and only the code actually acting on it matches on it (so adding a third case later is one compile error). Don't use `cancelled: bool` for this, a couple more cases and you've got three bools to check instead of one match.

If it's only text for the person reading the error (like "unmount it first"), you don't have to pass it at all. Make it its own error at the bottom, then everybody above just writes `.er(..)` and it's still in the report.

## Name it after your function

```text
// Bad
ConfigErr @ src/config.rs:12:20
`- ReadErr @ src/port.rs:31:9
   `- ReadErr { path: "port.txt" } @ src/files.rs:8:27
      `- No such file or directory (os error 2)

// Good
LoadConfigErr @ src/config.rs:12:20
`- ReadPortErr @ src/port.rs:31:9
   `- ReadFileErr { path: "port.txt" } @ src/files.rs:8:27
      `- No such file or directory (os error 2)
```

## Stop fighting inference (and don't wrap Err again)

```rust
// Bad
let config = read_config(path).er::<LoadErr>(LoadErr::config)?;
let mode = input.er(|| LoadErr::Missing)?;

match load_file(path) {
    Ok(file) => file,
    Err(error) => return Err(error).er(|| LoadErr::open(&path)),
}

// Good
let config = read_config(path).er(LoadErr::config)?;
let mode = input.er(LoadErr::missing)?;

match load_file(path) {
    Ok(file) => file,
    Err(error) => er_bail!(LoadErr::open(&path), error),
}
```

The derive already made `LoadErr::missing` for you, wrapping it in a closure is just noise. Your function already returns `ErResult<_, LoadErr>` so `::<LoadErr>` is spam. Same for a struct, `.er(|| ReadErr::new(path, msg))` is just `.er((path, msg))`. If you already matched out the error, just put it in `er_bail!`, no need to turn it back into an `Err` to call `.er()` on it.

## NEVER put a tree in a field on your error

```rust
// Bad
#[derive(Clone, Er)]
#[er(fmt = Self::report)]
pub struct OpenFailure {
    #[er(fmt_skip)]
    cause: ErShared<ErTree<OpenErr>>,
}

// Good
pub opened: Result<Speaker, ErSharedTree<OpenErr>>,
self.opened.as_ref().er(|| PlayErr::closed(id))?;
```

Errors belong in the tree. A tree hiding in a field won't show up in reports and `er_find` can't see it, so you end up writing your own report function just to print it. When a bunch of places need the same failure, `.er_share()` it and attach it below your error like any other failure.

## .er_with(), .er_with_tree(), .er_add() or .er_save()

```rust
// Keep the status from the upload error
upload(path).er_with(|err| err.status)?;

// Count all the failed uploads under the batch error
upload_all(files).er_with_tree(|tree| tree.er_find_all::<UploadErr>().count())?;

// The upload failed and deleting the temp file might fail as well
er_bail!(error.er_add(fs::remove_file(temp)));

// The server sent us its own report as text
er_bail!(error.er_save("server", report));
```

```rust
// Bad
read(path).er(()).er_save("path", path.display().to_string())?;

if let Err(error) = read(path) {
    er_bail!(error.er_add(PathErr::new(path)));
}

// Good
read(path).er(path)?;
```

Put data about this failure in fields on your error (paths, IDs, `JsData`, or a one-line string error). Sub errors are for other failures, and `.er_save()` is for full reports from outside your tree or stack traces. A `Vec<String>` field prints everything on one line, so for a list of failures use `er_all!("checks failed", failures)?` to print one per line.

## Save reports at arrival

```rust
// Bad, only prints where someone remembers to call render()
pub fn render<E: Error + 'static>(error: &ErTree<E>) -> String {
    let mut text = error.er_report();
    for reply in error.er_find_all::<ServerReply>() {
        text.push_str(&reply.body);
    }
    text
}

// Good, prints with every report from now on
client.send(request).er_save_with("server", |err| &err.body).er(id)?;
```

If a library returns a report string on its error, `.er_save_with()` it right where it arrives instead of writing some custom `render()` helper nobody remembers. (If the library returns `(error, report)`, the good old `.er()` already does this for you.)

## Don't throw away your error type for a String

`ErTree` doesn't implement `Clone` or `Debug`, so when a message enum or channel needs them it seems easy to make a `Result<(), String>` with `.er_report()` and lose `SaveErr`:

```rust
// Bad, now the user only has text and can't match / do flow stuff
Saved(Result<(), String>),
save(path).er_report()

// Good (still inside your code, needs Clone, no Debug): share the tree and attach it on arrival
Saved(Result<(), ErSharedTree<SaveErr>>),
save(path).er_share()
result.er(HandleErr::save)?; // on the receiving side

// Good (done with the tree / crossing a boundary, or you need Debug + Clone): finish with .er_split()
Saved(Result<(), (SaveErr, String)>),
save(path).er_split()
```

Don't turn your tree into a snapshot or a `String` just to send it over a channel either. If you're still in your own process, use `.er_share()` so you keep the real tree, types and locations.

## Overusing er_find

You can argue that a flaw with error reporting libs is that they at max only have the top error typed, and that is true, so a way that's easy to get around it is with searching/finding. The issue is that that's a runtime check and now your compiler can't help you if stuff changes.

```rust
// Bad, somewhere way up
if let Some(OwnerErr::Capacity) = error.er_find::<OwnerErr>() {
    return retry_later();
}

// Good, one layer up, then your caller just matches SourceErr::Capacity
publish(bytes).er_with(|err| match err {
    OwnerErr::Capacity | OwnerErr::Exhausted => SourceErr::Capacity,
    OwnerErr::Failed => SourceErr::failed(bytes),
})?;
```

## Showing an error isn't deciding anything

```rust
// Bad, picking words from inside the tree
let notice = if error.er_contains::<DeviceBusy>() {
    "Microphone is busy"
} else {
    "Microphone failed"
};
status.set(notice);

// Also bad, only shows the top message and loses everything underneath
status.set(error.top.msg);

// Good, just show the report
status.set(error.er_report());

// Good, logic matches your own type (set with .er_with one layer down)
if let MicErr::Busy = error.top {
    retry_later();
}
```

Only add enum cases when your code actually does something different on them (like retrying or falling back), and match on your own top error.

## Don't escape into Option (or let _ it away)

```rust
// Bad, a broken address and "no route" look exactly the same
fn route(server: &str) -> Option<Route> {
    let url = server_url(server).ok()?;
    let stored = Reflect::get(&storage, &"route".into()).ok()?;
    ..
}

let _ = socket.close().await;

// Good, the failure keeps going up
fn route(server: &str) -> ErResult<Route, RouteErr> {
    let url = server_url(server).er(server)?;
    let stored = Reflect::get(&storage, &"route".into()).er_val(|js| (server, js))?;
    ..
}

// Nothing listens anymore, so a failed send means nothing
let _ = finished.send(result);
```

`.ok()?` is the cheapest way out of an error, and after it nobody above knows anything failed. Between `.er()` and `.er_val()` you can handle pretty much anything, so don't drop into `Option` just to use `?` (only use `Option` when missing really is a normal answer).

If there's a fallback, let the caller see the error and decide. And if you ignore a result with `let _ =`, leave a quick comment on why it's fine to drop.

## Show it and go on

```rust
if let Err(error) = socket.close().await {
    eprintln!("{}", error.er_report());
}
```

Lets say a download finished we just couldn't close the socket (only do this where logs are actually read). Never return an empty list or `None`.

## Don't hide failures inside `Ok`

```rust
// Bad, failures split between Ok and Err
enum FetchOutcome<T> {
    Done(T),
    Rejected(String),
    TimedOut { seconds: u64 },
}

fn fetch(url: &str) -> ErResult<FetchOutcome<Data>, FetchErr>
fn fetch(url: &str) -> ErResult<Result<Data, String>, FetchErr>

// Good, every failure is a variant on your error
#[derive(Er)]
pub enum FetchErr {
    Connect { url: String },
    Rejected { url: String },
    TimedOut { url: String, seconds: u64 },
}

fn fetch(url: &str) -> ErResult<Data, FetchErr>
```

Returning `Ok(FetchOutcome::TimedOut { .. })` or `ErResult<Result<..>>` splits failures across two paths: `?` treats them as success, callers have to check a second time, and those failures lose the error tree and locations. If your caller needs to handle a failure case, make it a variant on your error enum.

## An Option of an error is just a Result

```rust
// Bad, is None good or bad here?
pub cleanup: Option<CleanupErr>,

// Good, starts as Ok(()) and tells you how it went
pub cleanup: Result<(), CleanupErr>,

er_all!(track, [detached, cleanup, release])?;
```

`None` is always an error in Er, so you can't put that `Option` in a list. If you really do mean "the first error so far", you can just do `if let Some(error) = first { er_bail!(track, error) }`.

## Add what you know, don't pass it down

```rust
// Bad, parse_port doesn't touch path (don't pass it down)
pub fn load_config(path: &Path) -> ErResult<u16, LoadConfigErr> {
    let text = fs::read_to_string(path).er(path)?;
    parse_port(&text, path).er(path)
}
pub fn parse_port(text: &str, path: &Path) -> ErResult<u16, ParsePortErr> {
    text.trim().parse().er((text, path))
}

// Good, each function only adds what it actually works with
pub fn load_config(path: &Path) -> ErResult<u16, LoadConfigErr> {
    let text = fs::read_to_string(path).er(path)?;
    parse_port(&text).er(path)
}
pub fn parse_port(text: &str) -> ErResult<u16, ParsePortErr> {
    text.trim().parse().er(text)
}
```

## Tests should check WHICH error

```rust
// Bad
assert!(write(&path, "x").is_err());
let error = write(&revoked_path, "x").unwrap_err();
assert!(error.er_report().contains("revoked"));
assert!(save(&path).is_ok());

// Good, in a test returning ErTest
er_assert_err!(write(&path, "x"), WriteErr::DifferentExisting(_));
let error = er_assert_err!(write(&revoked_path, "x"));
assert!(error.er_contains::<RevokedErr>());
save(&path)?;
```

[er-collected]: examples.md#already-collected-errors
