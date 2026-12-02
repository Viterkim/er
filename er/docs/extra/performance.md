# Performance

This is BASICALLY NOT RELEVANT! This is only if you really really really care, and are really interested. In most cases you will never ever hit this (also for other error handling libraries).

These comparisons are also not equal in many ways, most of the crates here don't make a tree/allow many of the functionality er/exn/rootcause/error-stack does, it's still fun to look at.

## Adding context

Every call fails and the error has a u32 in it. These times include dropping the error.

### Just the error

```text
SNAFU           0.6 ns     0 allocations
thiserror       0.6 ns     0 allocations
Er              1.0 ns     0 allocations
Anyhow           13 ns     1 allocation
Eros             16 ns     1 allocation
Exn              19 ns     2 allocations
rootcause        24 ns     3 allocations
error-stack      34 ns     5 allocations
```

### One error around it

```text
SNAFU           0.8 ns     0 allocations
thiserror       0.8 ns     0 allocations
Er              9.3 ns     2 allocations
Eros             21 ns     3 allocations
Anyhow           23 ns     2 allocations
Exn              33 ns     5 allocations
error-stack      41 ns     9 allocations
rootcause        53 ns     7 allocations
```

## Eight layers

Eight functions add their own context above the original error and half the calls fail, time per item including the oks, allocations per failure.

### Empty structs

```text
SNAFU           0.5 ns     0 allocations
thiserror       0.5 ns     0 allocations
Eros             39 ns     3 allocations
Er               43 ns     8 allocations
Anyhow           59 ns     9 allocations
Exn              78 ns    17 allocations
error-stack      79 ns    28 allocations
rootcause       170 ns    35 allocations
```

Er allocates one list of sub errors per layer. The empty errors themselves take up no space in their boxes.

### A u32 field

```text
thiserror       1.4 ns     0 allocations
SNAFU           1.5 ns     0 allocations
Eros             48 ns    11 allocations
Er               49 ns    16 allocations
Anyhow           60 ns     9 allocations
Exn              92 ns    26 allocations
error-stack     133 ns    37 allocations
rootcause       171 ns    35 allocations
```

### Static text

```text
SNAFU           2.4 ns     0 allocations
thiserror       2.4 ns     0 allocations
Eros             40 ns     3 allocations
Er               53 ns    16 allocations
Anyhow           62 ns     9 allocations
Exn              95 ns    26 allocations
error-stack     131 ns    37 allocations
rootcause       175 ns    35 allocations
```

### Formatted Strings

```text
Eros             87 ns    12 allocations
SNAFU            94 ns     9 allocations
thiserror        95 ns     9 allocations
Anyhow          114 ns    18 allocations
Er              124 ns    25 allocations
Exn             147 ns    35 allocations
error-stack     199 ns    46 allocations
rootcause       234 ns    44 allocations
```

## Hundred empty errors

One `TopErr(pub u32)` with a hundred unit errors underneath. `er_new!` gets an iterator of known failures, `er_all!` gets Results to check. A `Vec<Unit>` is cheap here because a unit struct takes up zero bytes.

```text
SNAFU Vec        0.8 ns     0 allocations
thiserror Vec    0.8 ns     0 allocations
Er, er_new!      213 ns     1 allocation
Er, er_all!      396 ns     7 allocations
Exn             1044 ns   108 allocations
rootcause       3831 ns   304 allocations
error-stack     4133 ns   411 allocations
```

## Compile time

Because you want to make many many error types with Er you think "wow compile times must be TERRIBLE". With a mix of unit structs, 2 field structs and 2 variant enums with one function per error:

```text
Cold build (deps + 10 errors):
thiserror    1219 ms
SNAFU        1680 ms
Er           1970 ms

10 errors (check / build):
Er             33 ms /   39 ms
thiserror      33 ms /   38 ms
SNAFU          38 ms /   45 ms

100 errors (check / build):
Er             71 ms /   82 ms
thiserror      72 ms /   85 ms
SNAFU         113 ms /  131 ms

500 errors (check / build):
Er            229 ms /  275 ms
thiserror     235 ms /  269 ms
SNAFU         474 ms /  581 ms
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

Er 0.10.0, thiserror 2.0.21, SNAFU 0.9.2, Anyhow 1.0.105, Exn 0.3.1, Eros 0.8.0, rootcause 0.13.0, error-stack 0.8.0.
