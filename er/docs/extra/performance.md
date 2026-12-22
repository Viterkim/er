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
Exn              20 ns     2 allocations
rootcause        24 ns     3 allocations
error-stack      25 ns     5 allocations
```

### One error around it

```text
thiserror       1.2 ns     0 allocations
SNAFU           1.2 ns     0 allocations
Er              9.8 ns     2 allocations
Eros             28 ns     3 allocations
Exn              34 ns     5 allocations
Anyhow           39 ns     3 allocations
error-stack      41 ns     9 allocations
rootcause        66 ns     8 allocations
```

## Eight layers

Eight functions add their own context above the original error and half the calls fail, time per item including the oks, allocations per failure.

### No data

```text
SNAFU           2.2 ns     0 allocations
thiserror       2.2 ns     0 allocations
Er               40 ns     8 allocations
Eros             44 ns     3 allocations
Anyhow           60 ns     9 allocations
Exn              75 ns    17 allocations
error-stack      79 ns    28 allocations
rootcause       174 ns    35 allocations
```

Er allocates one list of sub errors per layer. The empty errors themselves take up no space in their boxes.

### A u32

Anyhow, Eros and rootcause do `format!("port {port} is busy")` at each layer here, the others just keep the u32.

```text
SNAFU            16 ns     0 allocations
thiserror        16 ns     0 allocations
Er               46 ns    16 allocations
Exn              90 ns    26 allocations
Eros             99 ns    11 allocations
error-stack     106 ns    37 allocations
Anyhow          110 ns    17 allocations
rootcause       288 ns    43 allocations
```

### A path

```text
thiserror        57 ns     9 allocations
SNAFU            64 ns     9 allocations
Er               74 ns    25 allocations
Exn             120 ns    35 allocations
Eros            168 ns    20 allocations
error-stack     178 ns    46 allocations
Anyhow          182 ns    26 allocations
rootcause       328 ns    52 allocations
```

## Hundred errors

One error with a hundred `Port(pub u32)` underneath. We give `er_new!` an iterator of known failures, and `er_all!` gets Results to check. With thiserror and SNAFU we know they're all the same type so we can just use a `Vec<Port>`.

```text
SNAFU Vec       7.3 ns     1 allocation
thiserror Vec   7.8 ns     1 allocation
Er, er_all!    1313 ns   101 allocations
Er, er_new!    1314 ns   101 allocations
Exn            2221 ns   208 allocations
rootcause      4084 ns   305 allocations
error-stack    5257 ns   511 allocations
```

## Compile time

Because you want to make many many error types with Er you think "wow compile times must be TERRIBLE". With a mix of unit structs, 2 field structs and 2 variant enums with one function per error:

```text
Cold build (deps + 10 errors):
thiserror    1543 ms
SNAFU        2002 ms
Er           2215 ms

Cold build (deps + 50 errors):
thiserror    1505 ms
SNAFU        2069 ms
Er           2158 ms

10 errors (check / build):
Er             54 ms /   59 ms
thiserror      54 ms /   61 ms
SNAFU          67 ms /   78 ms

100 errors (check / build):
Er             97 ms /  124 ms
thiserror     100 ms /  124 ms
SNAFU         200 ms /  252 ms

500 errors (check / build):
thiserror     295 ms /  374 ms
Er            299 ms /  411 ms
SNAFU         996 ms / 1225 ms

5000 errors (check / build):
thiserror    2676 ms / 3912 ms
Er           3122 ms / 5169 ms
SNAFU       11509 ms / 13601 ms
```

Er pays once on the cold build (deps included), after that it's right next to thiserror and way faster than SNAFU. With thousands of errors in one crate it falls a bit behind thiserror (every error also gets its `new()` etc).

## Unsafe

### No unsafe

Er, thiserror, SNAFU and Exn don't use unsafe.

### Uses unsafe

Anyhow uses unsafe to keep its erased error as one pointer (custom vtable).

Eros uses it to move real errors back out of its erased union when narrowing it or making an enum.

Rootcause uses a lot for its erased Arc report, attachments and switching between typed and dynamic views.

Error-stack only has a few small casts and pinned Future helpers.

## Versions

Er 0.14.0, thiserror 2.0.21, SNAFU 0.9.2, Anyhow 1.0.105, Exn 0.4.0, Eros 0.8.1, rootcause 0.13.0, error-stack 0.8.0.
