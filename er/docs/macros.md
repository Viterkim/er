# Macros

Check out the main examples.md doc for patterns to use, this is mostly just for the macros specifically.

## Constructors

Both `Er` and `ErFormat` generate `new` for structs and a constructor method named after each variant for enums.

```rust,ignore
#[derive(Er)]
pub struct FindErr {
    pub query: String,
    pub account: u64,
}

FindErr::new("settings", 85);

#[derive(Er)]
pub enum ModeErr {
    Missing,
    Unknown { input: String },
}

ModeErr::missing();
ModeErr::unknown("turbo");
```

The arguments follow field order. Here `"settings"` becomes a `String`, and `85` becomes whatever type `account` is. You can add `#[er(exact)]` on a field if you want its exact type, no `Into`. Numbers, `bool` and `char` are always exact (or Rust can't tell what `85` is), so if you have a `u32` for a `u64` field it's `.er(u64::from(account))`.

You can change `query` to an `Option<String>` and `FindErr::new("settings", 85)` still works. You can pass what you'd pass for a `String`, or the whole Option.

With `Er`, you can use those same fields in `.er(("settings", 85))` and let the return type pick `FindErr`. If you add `#[er(default)]` (or `#[er(default = make_data())]`) on fields at the end, you can leave them out in `.er(..)`, `new` still needs all of them.

Normally just name the variant like `.er(|| ModeErr::unknown(input))` so it's obvious which variant is returned. In a big function where 8 out of 9 calls use the same variant, mark it `#[er(default)]` and pass its fields directly to `.er(..)` or `er_bail!(..)`.

`#[er(src_location)]` fills a `Location` for you, even with the `src_locations` feature off. `.er(..)`, `new` and `er_bail!` all record the line you called them from. (`.er(MyErr::new)` records a line inside Rust itself instead, so pass the fields directly there.)

Use `#[er(no_new)]` on a type (or a single enum variant) to turn off generated constructors and write your own.

If you renamed the `er` dependency in Cargo.toml, add `#[er(crate = other_name)]`.

## Wrap

If you need to implement another crate's trait on the whole error tree, Rust says no: you don't own `ErTree` or that trait. [Orphan rule](https://doc.rust-lang.org/reference/items/implementations.html#trait-implementation-coherence)

Wrap generates a type you *do* own around the tree:

```rust
// You write this
#[derive(Er)]
#[er(wrap(name = BaseErrWrap))]
pub struct BaseErr;

// You get this (plus a LOT of helpers, so you can treat it like the normal case)
pub struct BaseErrWrap {
    pub tree: ErTree<BaseErr>,
}
```

Let's look at an `Axum` handler, where we own `HandlerErrWrap` and can implement Axum's `IntoResponse` for it.

```rust
use axum::{
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Er)]
#[er(wrap)]
pub enum HandlerErr {
    NotFound,
    Internal,
}

// ? turns the normal Er tree into our Wrap
pub async fn handler(Path(name): Path<String>) -> Result<String, HandlerErrWrap> {
    let value = lookup(&name).er(HandlerErr::not_found)?;
    Ok(value)
}

impl IntoResponse for HandlerErrWrap {
    fn into_response(self) -> Response {
        let status = match self.tree.top {
            HandlerErr::NotFound => StatusCode::NOT_FOUND,
            HandlerErr::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };

        // Log the whole report, return only the top error
        error!("{}", self.tree.er_report());

        (status, self.tree.top.to_string()).into_response()
    }
}
```

Wrap and its Results still work with `.er()`, `.er_report()`, and `.into()` (from a plain error or a tree).

If the foreign API needs Display/Debug on the Wrap itself, add `output = report` (the whole tree) or `output = top` (only your error). Most crates that want you to impl their trait on your type don't care about std_error (like axum) so don't do it if you don't have to.

## Source

`#[er(source)]` marks a field as `Error::source()`. Er prints the cause underneath, so it omits the field from the error's own default output (add `show_in_parent` if you want it printed there as well).

Works with `Option`, `Box`, `Rc`, `Arc` and `ErShared`. For a pointer type alias like `type Cause<E> = Arc<E>`, add `#[er(source(deref))]` so the derive dereferences it.

## Generated code

```rust
#[derive(Er)]
pub struct PortErr {
    pub input: String,
}
```

Is roughly this ordinary Rust:

```rust
use std::{error::Error, fmt};

pub struct PortErr {
    pub input: String,
}
impl PortErr {
    #[must_use]
    pub fn new(input: impl Into<String>) -> Self {
        let input = input.into();
        Self { input }
    }
}
impl fmt::Debug for PortErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("PortErr");
        debug.field("input", &self.input);
        debug.finish()
    }
}
impl fmt::Display for PortErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}
impl Error for PortErr {}
```

The derive writes those impls. `.er()` comes from the `er` lib as an extension trait on errors.

Enums have a constructor per variant.

Fields are debug printed by default (including foreign types). In `#[er(fmt = "{input}")]`, `input` uses Display, or the classic `{input:?}` for Debug. Templates also support nested fields like `{oldest.0}` or `{details.message}`. `fmt_skip` leaves a field out, `fmt_censor` prints `*CENSORED*`.

In a public `SendError<E>` you can write `Rejected(#[er(fmt_skip)] E)` so the derive doesn't need `E: Debug`.

`fmt` sets both Display and Debug, or you can override just one with `fmt_display` or `fmt_debug` and leave the other alone:

```rust
#[derive(Er)]
#[er(fmt_display = "couldn't read {path:?}")]
pub struct ReadErr {
    pub path: PathBuf,
    pub attempts: u8,
}
```

Display prints the short message (reports use that one), Debug still prints `ReadErr { path: ..., attempts: ... }`. On enums you can put string formats on each variant that needs one.

You can use `fmt_display_alt` for `{err:#}` while normal Display and Debug keep their output:

```rust
#[derive(Er)]
#[er(fmt = "couldn't connect", fmt_display_alt = "couldn't connect to {host}, tried {attempts} times")]
pub struct ConnectErr {
    pub host: String,
    pub attempts: u8,
}
```

`{err}` and `{err:?}` print `couldn't connect`, while `{err:#}` prints `couldn't connect to db.local, tried 3 times`.

You can also use a formatting fn instead of a string for all of these, like `#[er(fmt_display_alt = Self::details)]`.

`ErFormat` generates the same constructors and Debug/Display without `Error`. Useful for structs and enums inside your error.

## Wrap with std_error

! WARNING ! Only add `std_error` with `output` if the foreign trait needs `Error` on the Wrap itself (Axum doesn't).

```rust
#[derive(Er)]
#[er(wrap(name = HandlerError, output = report, std_error))]
pub struct HandlerErr;

pub fn handler(input: &str) -> Result<u16, HandlerError> {
    let port = input.parse().er(())?;
    Ok(port)
}
```

In your tree it's a `HandlerError`, so `.er_find::<HandlerErr>()` doesn't find it. Use `.er_tree()` first and you have the normal tree again:

```rust
#[derive(Er)]
pub struct RequestErr {
    pub input: String,
}

pub fn request(input: &str) -> ErResult<u16, RequestErr> {
    handler(input).er_tree().er(input)
}
```

`output = top` doesn't hide the errors below, loggers can still read them through `source()`.
