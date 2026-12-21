# Features

Works on `no_std` too (it needs `alloc`), turn off the default features and pick back what you want.

## default features

`std, macros, src_locations`

## non-default features

`small_path_src, stack_traces`

## std

Lets `.er()` handle poisoned `Mutex` and `RwLock` locks and a failed `try_lock()` like any other error (`mutex.lock().er(())`).

Also lets `ErShared<PathBuf>` fields take `&Path` or `&str`, like a plain `PathBuf` does.

## macros

Convenience macros like `#[derive(Er)]`, `#[derive(ErFormat)]`, `er_new!`, `er_all!`, `er_until_ok!`, `er_add!`, `er_bail!`, `er_lib_callback!` and `er_assert_err!`.

## src_locations

Captures the file, line and column automatically when you make a tree.

## small_path_src, off by default

Cargo dependency paths (crates.io registry and git checkouts) are already shortened by default (like `aktor-0.1.0/src/lib.rs`), and workspace paths usually print as `src/lib.rs` or `engine/src/lib.rs` (so you WON'T need this). On some setups if you use local path dependencies on your pc, then you'll get the full path `/the/magic/src/folder/that/was/supposed/to/be/secret/src/a.rs`.

So this turns it into `secret/src/a.rs`. It just looks for the last `src` and gives you the path one step back from that.

If you don't want to restructure stuff you can enable it, but it only affects it when printing (it's still in your binary).

## stack_traces, off by default

Turns on `std`. [Capturing and printing traces](examples.md#stack-traces).

## Examples

```toml
[dependencies]
er = { version = "0.13", features = ["small_path_src"] }
```

```toml
[dependencies]
er = { version = "0.13", default-features = false, features = ["macros", "src_locations"] }
```

## Unsync / Single threaded platform

If you've got a platform that uses Rc/RefCell you can use the `er-unsync` version of the crate. Keep the name `er` so the derives can find it. It leaves `std` off by default since it's mostly for single threaded embedded stuff.

```toml
er = { package = "er-unsync", version = "0.13" }
```
