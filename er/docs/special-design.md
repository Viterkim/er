# Special design decisions in Er

A bunch of choices in Er look stupid at first, like returning a tuple `(MyError, String)`, no `Debug` or `Display` on trees, putting `.er()` everywhere, and making tiny error types for almost every function...

However they all fit together and most of them exist because the obvious alternatives quietly suck or have very very bad behaviour when interacting with other areas. Many seemingly simple issues are quite tricky to find solutions for which fit everything else, and most things are because rust's Error trait is bad (yes), and blanket implementation issues in rust are basically the biggest obstacle all error handling crates in rust are coping with.

## No `Debug` or `Display` on `ErTree`

In Rust nobody actually agrees on what `{error}` vs `{error:?}` should print. If you put the cause in `Display`, any reporter walking `source()` will print it twice. If you leave it out and log `{error}` you get 0 context.

So we exploit the type system by NOT implementing Debug/Display, so you are forced to decide and not use tribal knowledge tier level apis (which is nice).

The common thing most people do with rust errors where an error is basically just a container for something beneath + a display implementation is (imo) the same level as doing javascript tier nontyped raw strings and giving them magic values.

## Playing nice at the library boundary: `(MyError, String)`

Er is for both libraries and applications, and someone using your library should never have to use Er (or the same version of Er as you).

Let's say you want the full report of what went wrong on their computer.

```rust
pub fn listen(port: u16) -> Result<TcpListener, (ListenError, String)> {
    bind(port).er_split()
}
```

```rust
if let Err((ListenError::Busy { available }, report)) = radio::listen(85) {
    eprintln!("{report}");
    show_available_ports(&available);
}
```

The consumer just gets normal Rust types which is `ListenError` with real data (`Vec<u16>`) to match on, and a `String` report they can log or paste into a bug report. They don't need Er, don't care what version of Er you're on, and don't even have to know Er exists. (And the stuff you get on your own Er types, are not making your user get 'er').

It even bites you across versions of the same crate. An example like Rootcause which has separate Cargo features and conversion modules for `error-stack` 0.5, 0.6 and 0.7 because Rust treats those as three different `Report` types. [Rootcause 0.13](https://docs.rs/crate/rootcause/0.13.0/source/Cargo.toml.orig), [Rootcause 1.0](https://docs.rs/crate/rootcause/1.0.0/source/Cargo.toml.orig). And even then if a newer version comes out, and you take your users 'Report' type in, it wouldn't work.

And not directly related, but similar would be crates that hand their own report type across library boundaries. `exn-anyhow` has to walk Anyhow's causes and rebuild a chain of Exn frames out of text just to bridge two libraries. [exn-anyhow source](https://docs.rs/exn-anyhow/0.2.0/src/exn_anyhow/lib.rs.html#43-55)

With `(ListenError, String)` you get lucky and exploit that it's a pattern people generally don't use (so no blanket impl collisions) and that another crate on `anyhow`, `thiserror`, `rootcause`, or a totally different version of Er already knows what to do with a normal error and a `String`. And if the caller IS using Er, the good old `.er()` adds `ListenError` to their tree and automatically saves your report alongside it.

## Why is `.er()` so short?

If adding context is annoying people won't do it. Typing `.change_context_lazy(|| PortErr { input: input.to_owned() })?` on every fallible call is gonna be 85% of your code and next thing you know you're back to lazy `#[from]` enums or bare `?` with zero context.

I have a controversial opinion that Exn with 0.4 is giving up on the original vision of error design [Stop Forwarding Errors, Start Designing Them](https://fast.github.io/blog/stop-forwarding-errors-start-designing-them/), and the same thing with error-stack/rootcause not making it convenient enough to make new errors, and basically giving up and trying to say that an untyped top error is a good idea. I don't think it is, and i think the design of an untyped root is just backwards reasoning cuz there's too much friction making the many smaller errors.

```rust
let port = input.parse::<u16>().er(input)?;
read_config_file(path).er((port, enabled))?;
```

You might think the name is stupid, that's fine it is still recognizably 'error', 'er' is 2 letters which means it can trivially be prefixed on types, which means you don't get collisions (like exn::Result) and you can write `use er::*;` and get everything you need. This is crucial since developer experience sucks when importing extension traits, and because you don't want to have some er::Result which means you have to preface the std one now (and which makes code dishonest and harder to read vs just seeing ErResult).

## Public vs private boundary (app vs library is old rust meme propaganda)

The more you think about "anyhow for apps thiserror for libs" the more stupid it seems. Why is it based on some arbitrary 'category' for your code? Why is it not based on the needs of the types?

Using thiserror because it makes the errors your consumers get at the end, and then doing the same thing for all internal logic, makes no sense. That's like using unsafe C types all over your code just because you happen to call something at the end that needs it.
