# Extras

Run the benches from [performance.md](../er/docs/extra/performance.md) in `extras/`.

Time and allocations for all the libs

```sh
cargo run --release
```

Just Er

```sh
cargo run --release --bin calls
```

How long it takes to compile 10, 100, 500 and 5000 error types with Er, thiserror and SNAFU

```sh
cargo run --release --bin compile
```

How much Rust the derives and macros generate (bytes without whitespace)

```sh
cargo run --release --bin macros
```
