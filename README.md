# Er, errors with less r

Easy and convenient typed error handling (for applications and libraries).

Design typed errors around what your caller cares about without losing the original errors.

```toml
[dependencies]
er = "0.14"
```

[Full examples / usage patterns](er/docs/examples.md)

## Simple example

Use `.er()` on any result/error/option/tree to make an error tree/report (even on different types).

```rust
use er::*;
use std::{fs::read_to_string, path::{Path, PathBuf}};

// 'Er' implements `Error`, `Display`, `Debug` and creates helpers.
#[derive(Er)]
pub struct ReadFileErr {
    pub path: PathBuf,
}

pub fn read_file(path: &Path) -> ErResult<String, ReadFileErr> {
    read_to_string(path).er(path)
}
```

Printed with `error.er_report()`

```text
ReadFileErr { path: "/file/path/missing.txt" } @ src/main.rs:12:26
`- No such file or directory (os error 2)
```

`error.top` is a `ReadFileErr` (so `error.top.path` works). You should not manually set a source or do any From conversions.

## Comparison to anyhow/thiserror/error-stack

### With manual extra context

```rust
// er
let port = input.parse::<u16>().er(input)?;

// thiserror (typed but no tree/report)
let port = input.parse::<u16>().map_err(|source| PortErr { input: input.into(), source })?;

// anyhow
let port = input.parse::<u16>().with_context(|| format!("invalid port {input:?}"))?;

// error-stack (tree/report)
let port = input.parse::<u16>().change_context_lazy(|| PortErr { input: input.into() })?;
```

```rust
// er
#[derive(Er)]
pub struct PortErr {
    pub input: String,
}

// thiserror
#[derive(Debug, thiserror::Error)]
#[error("invalid port {input:?}: {source}")]
pub struct PortErr {
    pub input: String,
    pub source: std::num::ParseIntError,
}

// error-stack (using thiserror for the type)
#[derive(Debug, thiserror::Error)]
#[error("invalid port {input:?}")]
pub struct PortErr {
    pub input: String,
}
```

```text
// er
PortErr { input: "aint_even_a_number_cmon_man" } @ examples/er_context.rs:8:37
`- invalid digit found in string

// thiserror
invalid port "aint_even_a_number_cmon_man": invalid digit found in string

// anyhow
invalid port "aint_even_a_number_cmon_man"
Caused by:
    invalid digit found in string

// error-stack
invalid port "aint_even_a_number_cmon_man"
├╴at examples/error_stack_context.rs:10:37
│
╰─▶ invalid digit found in string
    ╰╴at examples/error_stack_context.rs:10:37
```

### Without manual extra context

```rust
// er
#[derive(Er)]
pub struct PortErr;

// thiserror
#[derive(Debug, thiserror::Error)]
pub enum PortErr {
    #[error("parse failed: {0}")]
    Parse(#[from] std::num::ParseIntError),
}

// error-stack (using thiserror for the type)
#[derive(Debug, thiserror::Error)]
#[error("PortErr")]
pub struct PortErr;
```

```text
// er
PortErr @ examples/er_no_context.rs:7:37
`- invalid digit found in string

// thiserror
parse failed: invalid digit found in string

// anyhow
invalid digit found in string

// error-stack
PortErr
├╴at examples/error_stack_lazy.rs:9:37
│
╰─▶ invalid digit found in string
    ╰╴at examples/error_stack_lazy.rs:9:37
```

```rust
// er
let port = input.parse::<u16>().er(())?;

// thiserror / anyhow
let port = input.parse::<u16>()?;

// error-stack
let port = input.parse::<u16>().change_context(PortErr)?;
```

## Detailed comparisons

If you want bigger / more detailed comparisons for `thiserror, anyhow, snafu, error-stack, rootcause, exn, eros, problemo` or you are thinking "why not one of those?"

[Simple comparison: basic usage, context and output](er/docs/simple-error-comparison.md)

[Tricky comparison: multiple errors, using their data and public boundaries](er/docs/tricky-error-comparison.md)

## A multi function example

```rust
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
    // Nothing gets built unless it fails
    let e = (port, enabled);

    read_config_file(path).er(e)?;
    port.parse::<u16>().er(e)?;
    enabled.parse::<bool>().er(e)?;

    Ok(())
}

// Aggregate/collect errors
pub fn check_config_collect(path: &Path, port: &str, enabled: &str) -> ErResult<(), ConfigErr> {
    let e = (port, enabled);

    // Different error types are fine
    er_all!(e, [
        read_config_file(path),
        port.parse::<u16>(),
        enabled.parse::<bool>(),
    ])?;

    Ok(())
}
```

```text
ConfigErr { port: "nope", enabled: "nah" } @ src/main.rs:44:5
|- ReadConfigFileErr @ src/main.rs:19:21
|  `- ReadFileErr { path: "/file/path/missing.txt" } @ src/main.rs:12:26
|     `- No such file or directory (os error 2)
|- invalid digit found in string @ src/main.rs:46:9
`- provided string was not `true` or `false` @ src/main.rs:47:9
```

## Using 'er'

You (or your agent) should read the [examples / patterns](er/docs/examples.md), with common mistakes in [good and bad](er/docs/good-and-bad.md).

### Helpers / constructors

Structs: `.er(())`, `.er(path)` and `.er((port, enabled))` for 2+ fields.

Enums: variants like: `.er(|| ModeErr::variant_name(arg1))`.

Copy values/references (like `&Path`, or `&path` if you own it) you can write without a closure (they only get converted on fails).

For owned values or a lookup like `user.name()` use `.er(|_| (path, user.name()))`. To read the error use `.er_with(|err| (path, err.kind()))`.

The type is inferred so just use the helpers(calls .into() for you etc)... But you can also manually write `.er(|| MyTypeErr { a, b })`.

### Making errors

Most functions that deal with errors should have their own error type directly above the function. That forces you to add context with `.er()` (otherwise you can just `?` the same error all the way up).

```rust
// You don't have to do '#[er(fmt)]' and you don't have to 'hide' what's going on.
#[derive(Er)]
pub struct PortErr {
    pub input: String,
}

pub fn port(input: &str) -> ErResult<u16, PortErr> {
    input.parse().er(input)
}

// Relevant context for your logs / consumer
#[derive(Er)]
pub struct LoadPortErr {
    pub path: PathBuf,
    // Include messages in the type itself, don't use `#[er(fmt)]`
    pub msg: &'static str,
}

pub fn load_port(path: &Path) -> ErResult<u16, LoadPortErr> {
    // Usually pass values directly, no .as_ref()/.as_str()
    let text = read_to_string(path).er((path, "can't read port file"))?;
    let input = text.trim();

    if input.is_empty() {
        er_bail!((path, "no port given"));
    }

    port(input).er((path, "invalid port"))
}
```

Your errors shouldn't be huge pyramids. Give your caller data to control logic/flow (the lower errors are there for printing below automatically, and your data/flow is what you decide).

Rust has a type system you can use... Put your message separately as a field and have the other data alongside instead of abusing 'String' and `#[er(fmt)]` (er will format it automatically).

Carry data up with `.er_with(|err|)` instead of runtime searching (`.er_find()`). When your caller needs to handle one failure differently, look at the error below and make it a variant so they can just match on it:

```rust
#[derive(Er)]
pub enum SaveErr {
    DiskFull { path: PathBuf },
    Failed { path: PathBuf },
}

pub fn save(path: &Path, text: &str) -> ErResult<(), SaveErr> {
    fs::write(path, text).er_with(|err| match err.kind() {
        ErrorKind::StorageFull => SaveErr::disk_full(path),
        _ => SaveErr::failed(path),
    })
}

// Caller just matches on it, the io error is still in the report
if let Err(error) = save(path, text) {
    match error.top {
        SaveErr::DiskFull { .. } => stop_recording(),
        SaveErr::Failed { .. } => {}
    }
}
```

If you want to share data without cloning you can use `ErShared<T>` on fields, or `.er_share()` on a tree/result when several places need the same failure (and those can even be sub branches on owned trees).

### Don't use .map_err()

Do NOT use `map_err` with Er. It's easy to accidentally nuke the tree/report, and there's `.er_split()` for the final boundary (there's also `.er_report()` for just the String).

If a foreign error can't be used (it borrows / isn't `Send`), you can use `.er_fix()` as long as it has `Display`.

### Picking between the report and the top (or unwrapping)

To avoid Debug/Display implicitly meaning either a report or the top error, you need to specify which you want with `.er_report()` or `error.top`.

### Give your public consumer a non 'er' error

When you (as a library) want to give your consumer an error, don't give them an `ErTree`(it's a felony), give them a boring normal error (with `#[derive(Er)]`).

I recommend using namings for internal/public errors like: `Err`(internal)/`Error`(public).

You can use `.er_split()` to give your user a `(MyError, String)`. This means that your consumer does not need 'er'.

```rust
// Library where they might care: give em' the error and the report
// Think of it as converting your 'ErResult/ErTree' into its top + the report.
pub fn open(path: &Path) -> Result<File, (OpenError, String)> {
    open_file(path).er_split()
}
```

Or for cases like a service/API where you want to log the report, and only return the error itself you can use `.er_split_with(...)`:

```rust
// Service / API: log the full report yourself, only send back the public error
pub fn open_public(path: &Path) -> Result<File, OpenError> {
    open_file(path).er_split_with(|(error, report)| {
        error!("{report}");
        error
    })
}
```

Even as a library, handing your consumer that string report means way better bug reports from users and a much easier time debugging than some vague friendly message (and thiserror people can impl from (YourError, String)).

## Philosophy

The distinction should not be app/lib error handling, it should be consumer/boundary based.

Worse errors/types lead to worse logic/flow.

The inner error should not dictate your error type design.

It's not the user's fault when mistakes happen. There should be helpers to avoid mistakes (`.er_with(|err|)`, `ErTree` not having `Debug` / `Display`, `er_split()` etc).

## Benefits

'er' does not leak itself to your consumer of your public types, this means that your consumer does not rely on having er.

Simple api with examples/patterns for all cases (for humans), with do's and don'ts (for agents who might like thiserror a little too much).

## Unsync / Single threaded platform

If you've got a platform that uses Rc/RefCell (single threaded embassy etc) you can use `er-unsync` (name it `er` so the derives can find it).

```toml
er = { package = "er-unsync", version = "0.14" }
```

## Docs

### Repo links (from `./er/docs/`)

[Examples / Patterns - For humans and agents](er/docs/examples.md)

[Good and bad - Mostly for agents](er/docs/good-and-bad.md)

[Design decisions that might seem weird](er/docs/special-design.md)

[Changelog](er/docs/changelog.md)

[Features](er/docs/features.md)

[Macros](er/docs/macros.md)

[Performance](er/docs/performance.md)

[GitHub Repo](https://github.com/Viterkim/er)

### External links

[Docs.rs](https://docs.rs/er/0.14.2/er/)

[Crates.io for the lib](https://crates.io/crates/er)

[Crates.io for the macros](https://crates.io/crates/er-macros/)

[Crates.io for the unsync lib](https://crates.io/crates/er-unsync)

[Lib.rs](https://lib.rs/crates/er)
