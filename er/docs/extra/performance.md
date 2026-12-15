# Performance

This is BASICALLY NOT RELEVANT! This is only if you really really really care, and are really interested. In most cases you will never ever hit this (also for other error handling libraries).

These comparisons are also not equal in many ways, most of the crates here don't make a tree/allow many of the functionality er/exn/rootcause/error-stack does, it's still fun to look at.

You can [run them yourself](../../../extras/README.md).

## Adding context

Every call fails and the error has a u32 in it. These times include dropping the error.

### Just the error

```text
SNAFU           0.7 ns     0 allocations
thiserror       0.7 ns     0 allocations
Er              1.0 ns     0 allocations
Eros            9.5 ns     1 allocation
Anyhow           13 ns     1 allocation
Exn              19 ns     2 allocations
rootcause        24 ns     3 allocations
error-stack      25 ns     5 allocations
```

### One error around it

```text
thiserror       1.2 ns     0 allocations
SNAFU           1.2 ns     0 allocations
Er              9.6 ns     2 allocations
Eros             28 ns     3 allocations
Exn              34 ns     5 allocations
Anyhow           39 ns     3 allocations
error-stack      42 ns     9 allocations
rootcause        65 ns     8 allocations
```

## Eight layers

Eight functions add their own context above the original error and half the calls fail, time per item including the oks, allocations per failure.

### No data

```text
SNAFU           2.1 ns     0 allocations
thiserror       2.2 ns     0 allocations
Er               39 ns     8 allocations
Eros             43 ns     3 allocations
Anyhow           58 ns     9 allocations
Exn              75 ns    17 allocations
error-stack      80 ns    28 allocations
rootcause       175 ns    35 allocations
```

Er allocates one list of sub errors per layer. The empty errors themselves take up no space in their boxes.

### A u32

Anyhow, Eros and rootcause do `format!("port {port} is busy")` at each layer here, the others just keep the u32.

```text
SNAFU            15 ns     0 allocations
thiserror        16 ns     0 allocations
Er               45 ns    16 allocations
Exn              92 ns    26 allocations
Eros             99 ns    11 allocations
error-stack     104 ns    37 allocations
Anyhow          109 ns    17 allocations
rootcause       287 ns    43 allocations
```

### A path

```text
thiserror        58 ns     9 allocations
SNAFU            62 ns     9 allocations
Er               74 ns    25 allocations
Exn             120 ns    35 allocations
Eros            170 ns    20 allocations
error-stack     184 ns    46 allocations
Anyhow          185 ns    26 allocations
rootcause       328 ns    52 allocations
```

## Hundred errors

One error with a hundred `Port(pub u32)` underneath. We give `er_new!` an iterator of known failures, and `er_all!` gets Results to check. With thiserror and SNAFU we know they're all the same type so we can just use a `Vec<Port>`.

```text
thiserror Vec   7.5 ns     1 allocation
SNAFU Vec       7.5 ns     1 allocation
Er, er_new!    1277 ns   101 allocations
Er, er_all!    1279 ns   101 allocations
Exn            2177 ns   208 allocations
rootcause      4022 ns   305 allocations
error-stack    5203 ns   511 allocations
```

## Compile time

Because you want to make many many error types with Er you think "wow compile times must be TERRIBLE". With a mix of unit structs, 2 field structs and 2 variant enums with one function per error:

```text
Cold build (deps + 10 errors):
thiserror    1223 ms
SNAFU        1711 ms
Er           1864 ms

10 errors (check / build):
thiserror      35 ms /   43 ms
Er             36 ms /   42 ms
SNAFU          48 ms /   59 ms

100 errors (check / build):
thiserror      82 ms /  104 ms
Er             85 ms /  111 ms
SNAFU         182 ms /  232 ms

500 errors (check / build):
thiserror     277 ms /  365 ms
Er            300 ms /  412 ms
SNAFU         930 ms / 1152 ms
```

Er pays once on the cold build (deps included), after that adding more errors scales right alongside thiserror and way faster than SNAFU.

## Unsafe

### No unsafe

Er, thiserror, SNAFU and Exn don't use unsafe.

### Uses unsafe

Anyhow uses unsafe to keep its erased error as one pointer (custom vtable).

Eros uses it to move real errors back out of its erased union when narrowing it or making an enum.

Rootcause uses a lot for its erased Arc report, attachments and switching between typed and dynamic views.

Error-stack only has a few small casts and pinned Future helpers.

## Versions

Er 0.12.0, thiserror 2.0.21, SNAFU 0.9.2, Anyhow 1.0.105, Exn 0.4.0, Eros 0.8.1, rootcause 0.13.0, error-stack 0.8.0.
