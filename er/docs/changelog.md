# 0.14.2

Docs.

# 0.14.1

Better comp errors for an owned `PathBuf` or `String` (and for other people's errors that aren't `Send + Sync`).

Docs.

# 0.14.0

When nothing says which error you mean (in a list, a `let` or the middle of a chain) you have to name it now, like `job().er_val::<JobErr>(JobErr::new)`. Rust used to go through all your errors and take the only one that fit, so adding an error could break a file you didn't even touch.

Errors you never use now show rustc's normal dead code warning.

The `er_lib_callback!` functions are called `user_report`, `user_split`, `into_user_report` and `into_user_parts` now, the old names ended up on your users' errors.

`.er()` on a `std_error` Wrap (the rare shitty edge case) keeps the errors below it now. Loggers see them too, even with `output = top`.

`for_each_line()` on a Wrap gives you the whole report now, also with `output = top`.

`?` on a `#[er(wrap)]` type works in a function that returns `(MyError, String)`.

`#[derive(Er)]` works with more than one lifetime.

Fixed `.er_find_all()` taking forever with shared trees, empty `[saved]` titles, and giant reports from retry loops.

Compiles faster, smaller wasm, better compile errors.

# 0.13.0

`er_lib_callback!` added, for libraries that run their user's function (works with `Error`, `Box<dyn Error>`, `anyhow::Error`, `ErResult`, `(MyError, String)` and `String`).

`.er_at(caller)` added, shows your caller's line instead of where you called `.er()` (for async, where `#[track_caller]` doesn't work).

Fix comp error text for '{}' in `er_bail!((), "no route for /users/{id}")` (put the text in a `const`).

Better compile error for owned `PathBuf` or `String` to `.er()` (tells you to borrow it).

Better compile error for a `?` without `.er()` (tells you to put it there).

`#[deprecated]` on your own error doesn't break the build with `deny(warnings)` anymore (same for a deprecated type in a field you put `#[allow(deprecated)]` on).

`ErMain` doesn't print `MainError` on top of a shared error you saved something on (so same behaviour as a non shared/normal one).

`ErPanic` is gone, `reader.join().er_val(|panic| (name, panic))` is now `reader.join().er_panic(name)` (take the panic field off your error, it's below it now). `ErPanic::from(panic)` is `panic.er_panic_text()`.

`#[er(src_location)]` prints the line instead of the type (manual non ErTree capturing edge cases). 

Docs.

# 0.12.1

`er_bail!((), "couldn't save {error:?}")` is a compile error now.

Docs.

# 0.12.0

`er_all!` gives you values so `er_try!` is gone. With a list you get a tuple and with a `Vec` or an iter you get a `Vec`. This also means you gotta do `Ok(())` now if you used it as unit return type.

Added `er_until_ok!((), [read_file(path), read_file(backup)])` which runs until the first one oks which can be cool for recovery logic (nested if let Err do this blabla). 

Renamed `.er_collect()` to `.er_collect_until_err()`, it stops at the first error.

`None` is now consistently regarded as an error and you can't put an `Option` directly in `er_all!`, `er_bail!`, `er_new!`, `er_add!` or `.er_add()` anymore (they used to skip `None`). If you had `result.err()` you should pass the `result` (don't put `.er(..)` on the `.err()` or your error is POOF). Also any `Option` you can just do `.er::<UserErr>(id)`, or `.er_flat().er::<ReadErr>(())` for stuff like `Option<Result<..>>`.

Gave up `, _` in `.er_val::<SaveErr, _>(..)` so now it's `.er_val::<SaveErr>(..)` like `.er::<SaveErr>(..)` (same goes for `.er_with()`, `.er_with_mut()` and `.er_with_tree()`).

Fixed `Option<T>` fields, so now you can give an `Option<PathBuf>` a `&Path` like you would a `PathBuf`. If you pass on an `impl Into<Option<PathBuf>>` you need a little `.into()` now, you don't need it anywhere else.

`.er()` can now be used on `Box<dyn Error>` and if it isn't `Send` + `Sync` er can only keep the text.

In `.er_fix()` you can return anything you can with `.er()` like a `(MyError, String)` or `Box<dyn Error>`.

`Box<ErTree<MyErr>>` can always be used everywhere you'd use a tree now, so if clippy whines you can use that.

Fix derives not respecting `#[allow(..)]` on your type.

Performance fixes.

# 0.11.1

Added the alias `ErSplit<T, E>` for `Result<T, (E, String)>`. It's just an alias, and won't leak to users if you are a lib.

Docs changes (like `.er_fix()` is in the docs now (examples.md etc), for foreign errors er can't keep).

In `main() -> ErMain` you can just `?` a `Result<_, (MyError, String)>` and it'll print the report. With `.er(())?` you don't get `MainError` on top of a single error anymore.

Added `er::prelude` for clippy pedantic projects.

`er_bail!("missing {}", path)` is a compile error. The second arg is for sub errors, use fields like `er_bail!((path, "missing"))`.

A `pub` struct gets a `pub fn new` and `.er(..)` even with private fields now. Use `#[er(no_new)]` to skip both.

Fixed a possible deadlock in `er_try!` with 5+ items (or a panic with `borrow_mut()`).

Fixed `.er_find_all()` sometimes missing errors in shared trees.

Fixed stack traces starting with a bunch of er's own functions when you ran the program from your home folder (own code now).

Various fixes, better compile errors and performance improvements.

# 0.11.0

`er_all!`, `er_add!`, `er_new!` and `er_bail!` support `#[cfg(..)]` on list items like an array does.

`ErSharedTree` is `PartialEq` and `Eq` (same failure, like `ptr_eq`), so state holding one can just derive them.

`.er_save_with()` gets the top on a tree like `.er_with()` does, so `|err| &err.body` works on both.

Compile errors are shorter and lead with the fix.

`#[er(default)]` `Option` fields gets what the inner gets as well, so `.er((op, &dir))` fills an `Option<PathBuf>` like it would with a `PathBuf`.

Added `.er_fix()` for changing a foreign error by value (like one borrowing your input).

`er_add!`, `er_new!` and `er_bail!` drop each item's temp before the next one runs (like `er_all!`), so two items taking the same lock don't lock.

Performance improvements.

Docs changes.

# 0.10.1

`#[er(default)]` on enum variants works now, so `.er(..)`, `er_bail!(..)`, `.er_with(..)` etc tries to make the default variant.

Added `.er_with_mut(|err| ...)` so you can do stuff like `.take()` recovery values out of owned errors/trees without .clone().

`.er()` takes `try_lock()` and Condvar `wait_timeout()` errors too, and an `ErSharedTree` can `.er_save()` directly.

Docs changes.

# 0.10.0

Added `.er_flat()` for nested `Result` / `Option` layers (like `tokio::spawn(..).await.er_flat().er(ctx)?`), `.er()` on `Poll` results for streams, and `ErPanic` for `join()` / `catch_unwind` payloads.

Removed the `_wrap` helpers (`.er_wrap()`, `.er_with_wrap()`, etc.). On a `std_error` Wrap just call `.er_tree()` and use the normal methods.

`std` is on by default now (turn off default features for `no_std`). With `std`, `.er()` and `.er_with()` also handle poisoned `Mutex` and `RwLock` locks.

Renamed `format` to `fmt` and added `fmt_` to `display`, `display_alt`, `debug`, `skip` and `censor`. Using an `Option` directly in a template like `{host}` is now a compile error, use `{host:?}`.

`ErMain` uses `Ok` first like `Result`, so `ErMain<AppErr>` becomes `ErMain<(), AppErr>` (and `ErMain<ExitCode>` works now). Also added `ErOk(value)` for ending closures and async blocks that return an `ErResult`.

Sub errors and saved reports live in one `sub` list (`ErSub`) now and print in the order you add them, so `tree.nodes` and `tree.saved` are gone (and `snapshot.entries` / `snapshot.saved` are now `snapshot.rows`). Replaced the old walking helpers (`er_children`, `er_descendants`, `er_entries`, `er_saved`, `er_view`, etc.) with `er_sub()` and `er_walk_tree()`, and renamed `ErNode` to `ErBranch` (`IntoErBranch`).

`.er_save(title, value)` takes text, a snapshot, a backtrace or a lazy closure, and `.er_save_with(title, |err| &err.body)` replaces the old closure with error shape (the `(path, code).er_save(..)` one is byebye).

`src_location` is now an `Option` (kept on snapshots even with `src_locations` off). Cargo dependency paths and saved stack traces both print shorter by default now.

`ErShared<str>`, `ErShared<[T]>` and `ErShared<Path>` convert from borrowed and owned values and implement `Default`.

Constructors match your type's visibility (private fields restrict `new` and turn off public tuple `.er(..)`), `#[non_exhaustive]` skips constructors, and `#[er(no_constructors)]` is now `#[er(no_new)]` (works on single variants too).

Various fixes and speedups: source loops cut off cleanly, `.er_test()?` keeps both lines on helpers, and faster runtime, reports and macro expansion.

# 0.9.0

Public boundaries now use `.er_split()` for `(MyErr, String)` (or `.er_split_with(...)`), replacing `.er_into()` and the `into_*` attributes. The good old `.er()` on `(MyErr, String)` keeps both.

Renamed `.er_report_string()` to `.er_report()`.

Removed `ErReport`, `ErTop` + their views, `.er_top()` and `.er_top_string()` (you can/could always `.top` on a tree and `.top()` on a snapshot).

Replaced `.er_for_each_entry(..)` with `.er_entries()`. Removed `.er_at_index()` and `ErErrorIndex`.

`.er(path)` and `.er((path, port))` take `Copy` fields directly without a closure.

`.er_with()` and `.er_val()` accept finished errors straight from the closure (solve an edge case which had `er_built` as cope).

Added `er_new!()`, `.er_share()` for `ErSharedTree`, and `.er_save()` for attaching reports, snapshots and backtraces (and removed `.er_trace()`).

Added `er_assert_err!()`. `ErTest` not behind a `test` feature(its gone). Renamed `.unwrap_report()` / `.expect_report()` to `.er_unwrap()` / `.er_expect()` (when on earth would you unwrap and just see the top err, gg).

Now you should use `ErMain` (or `ErMain<AppErr>`) instead of `Result<(), ErReport<AppErr>>`.

`#[er(default)]` is for the fields towards the end and `.er(..)` can leave off any number of them as args.

`ErShared<String>` fields now can take `&str` and `ErShared<PathBuf>` now can take `&Path` (if you use the new `std` feature).

Wraps can use `.into()` or `?` (and `std_error` wraps which you shouldn't use have `.er_wrap(..)` / `.er_with_wrap(..)`).

`#[er(source)]` leaves the cause out of top default output (use `#[er(source, show_in_parent)]` to make official rust people angry https://blog.rust-lang.org/inside-rust/2021/07/01/What-the-error-handling-project-group-is-working-towards/ but Error in rust is such a shit trait/standard so who cares).

Removed `lazy`, `serde`, `Layout` and `.single_line()`. Name `er-unsync` as `er` in Cargo.toml so the derives can find it.

Faster ok path on `.er()`, `.er_with()`, `.er_save()` and `er_all!` (gotta go fast).

# 0.8.1

Performance fix in iterator next. 

Docs changes.

# 0.8.0

Removed `.opaque_err()` and `ErAsError`. Instead export your saved diagnostics with `.er_into()` (or use an explicit Wrap to keep a live tree on the external trait cases).

For your error types where you maybe don't use the tree, you can now use `#[er(src_location)]` which captures a location on your type instead of on the tree (and leaves the field out of constructor args). You can use it above a `pub some_name: ErSrcLocation` field (which is just an alias for `&'static core::panic::Location<'static>`).

Added `#[er(display = "...")]` and `#[er(debug = "...")]` which override each output, `format` still does both. Also now `display_alt` for `{:#}` (each can also take a formatting functions).

`#[er(default)]` lets tuple helpers omit fields. Use `#[er(default = make_data())]` for your own fallback. Supplying those fields still works.

`.er_val()` now takes the same field and tuple helpers as `.er()`, like `.er_val(|v| (path, v))` (for old finished struct there's `er_built(...)`, same as `.er_with()`, but just use the new pattern like on `.er()`).
Replace `.er_val(DeviceErr::new)` with `.er_val(|v| v)` for a single field.

`.er_into()` now gets the owned report and uses those helpers too, like `.er_into(|report| report.er_report_string())`.

Automatic report saving now uses ordinary field conversions. `ErFromTree` is gone, use `.er_into()` to finish the conversion.

For automatic `into_*` filling, change `.er_into(|_| ())` to `.er_into(|report| report)`. With extra fields, change `.er_into(|_| fields)` to `.er_into(|report| (report, fields))`.

Snapshot Results get the printing and unwrap helpers. `ErSnapshotReport` and `ErSnapshotTop` now own the snapshot, rename the old borrowed types to `ErSnapshotReportRef` and `ErSnapshotTopRef`. Snapshot report/top views no longer implement `Error`. Save their diagnostics in an ordinary error when a foreign API requires one.

`.er_test()?` now also handles `Result<T, ()>`.

# 0.7.0

`.er_with()` takes fields now, example: `.er_with(|err| (err.code, path))`. Use `er_built(...)` if you assemble the whole error yourself. Same for the tree and Wrap forms.

Add the `er-unsync` crate which is the same api with Rc sharing and stored errors without Send/Sync requirements.

`.er_into()` can fill extra fields, like `.er_into(|_| (request_id, path))`.

# 0.6.0

Add `.er_into(|tree| ...)` for converting to public errors with a report or snapshot.

Add `.er_report_string()` / `.er_top_string()` and `.er_snapshot()` on Results.

Add `.er_test()` for Options and Results.

Make `er_bail!()` take the tuple/convenience constructors.

Accept bare errors and trees in `er_all!()` / `er_add!()` collections.

Fix helpers on Wrap and ErTest.

# 0.5.3

Add optional #[er(source)] for public boundary errors (not the reports/trees).

# 0.5.2

Make docs more explicit++ (after feedback).

# 0.5.1

Make docs more explicit.

# 0.5.0

Added `er_try!(top, [results])`, like `er_all!(top, [results])` but it gives you the Ok values back if they all succeed.

Enabled the `test` feature by default.

`ErTest` now does `?` without `.er()` (but a failure from another `ErTest` passes through without adding context, so use a specific type for your test helpers).

For `ErTest` renamed the `TestError` type to `ErTestError` so `use er::*` doesn't take a potential user error name in tests. It still prints as `TestError`.

`.unwrap_report()` and `.expect_report(message)` added.

# 0.4.0

New `.er_add([error])` instead of `with_part` and `push_part`.

`er_add!(tree, [first, second])` added (mixed types and results behind the `macros` feature).

`.er_with(|err|)` now gets the 'top' error instead of the tree. So `err.top.path` is now `err.path` (If you need the old one, you can use `.er_with_tree(|tree|)`).

Add `ErShared<T>` for sharing data between errors by passing `&err.field` (used with `.er_with(|err|)`).

# 0.3.0

`Er<T, E>` renamed to `ErResult<T, E>`.

Rename extension traits, now ends in `Ext`, like `ErResultExt` and `ErErrorExt`.

Add the macro `er_bail!()` (needs the `macros` default feature).

Add the `stack_traces` feature with optional stack traces with `.er_trace()`, they follow the tree and you have to print them yourself.

Add `.er_at_index()` / `.er_at_path()` for finding the error via an index/path in the tree.

IntoErNode is now IntoErPart, so moving a subtree keeps its traces too.

For iter added `.er_collect()` for collecting and stopping on the first error, or `.er_collect_all()` which keeps going and adds all as sub errors.

`er_all!` now supports errors, results and trees (also mixed).

Fix line numbers on non Er errors in er_all!().

Raw errors take `.er(context)` like results and trees.

`.er_wrap()` now supports the construction helpers.

# 0.2.1

Cleanup / simplify the docs (especially readme.md).

# 0.2.0

Struct errors can now also use `.er(())`, `.er(|_| path)` or `.er(|_| (machine, token))` without repeating the error name.

Reports now only print the source location the first time if it's repeated.

`TestEr` is now `ErTest` and now uses the regular `.er(())`. (still uses the `test` feature).

Add option for ErLazy (I don't recommend using it, enabled with the `lazy` feature).

`.er_from_wrap(...)` is now `.er_wrap(...)`.

`er_find()` chains no longer allocate while searching (and inlined some iter stuff).

`er_find_all()` uses a faster lazy search.

Docs: Recommending `Err` for error names like `NameErr` instead of `NameEr`. And recommend using `NameError` for the public external non Er types. And `let e = ||` for closures.

Docs: `tricky-error-comparison.md` docs added (foreign errors, own errors, the original error, string context, typed context, using / consuming, public boundary).

Docs: `performance.md`, niche little thing.

# 0.1.3

Readme and docs changes.

Optional serde for snapshots.

Add `.er_with(|tree|)` / `.er_with(|err|)` to copy fields off the previous error, without `map_err` accidentally destroying the tree.

# 0.1.2

Accidentally pushed stuff with wrong readme. And you can't undo it great.

# 0.1.1

Initial release (yes, the 'Er' name was taken by a spam crate, and i accidentally pushed an older `er-macros` `0.1.0` early).
