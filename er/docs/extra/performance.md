# Performance

This is BASICALLY NOT RELEVANT! This is only if you really really really care, and are really interested. In most cases you will never ever hit this (also for other error handling libraries).

These comparisons are also not equal in many ways, most of the crates here don't make a tree/allow many of the functionality er/exn/rootcause/error-stack does, it's still fun to look at.

## Adding context

Every call fails and the error has a u32 in it. These times include dropping the error.

### Just the error

```text
thiserror       0.6 ns     0 allocations
SNAFU           0.7 ns     0 allocations
Er              1.0 ns     0 allocations
Anyhow           13 ns     1 allocation
Eros             18 ns     1 allocation
Exn              24 ns     2 allocations
rootcause        24 ns     3 allocations
error-stack      34 ns     5 allocations
```

### One error around it

```text
SNAFU           0.9 ns     0 allocations
thiserror       1.0 ns     0 allocations
Er              9.3 ns     2 allocations
Anyhow           23 ns     2 allocations
Eros             25 ns     3 allocations
Exn              34 ns     5 allocations
error-stack      43 ns     9 allocations
rootcause        52 ns     7 allocations
```

## Eight layers

Eight functions add their own context above the original error and half the calls fail, time per item including the oks, allocations per failure.

### Empty structs

```text
thiserror       0.6 ns     0 allocations
SNAFU           0.6 ns     0 allocations
Er               42 ns     8 allocations
Eros             42 ns     3 allocations
Anyhow           62 ns     9 allocations
Exn              78 ns    17 allocations
error-stack      80 ns    28 allocations
rootcause       179 ns    35 allocations
```

Er allocates one list of sub errors per layer. The empty errors themselves take up no space in their boxes.

### A u32 field

```text
SNAFU           1.6 ns     0 allocations
thiserror       1.6 ns     0 allocations
Er               46 ns    16 allocations
Eros             49 ns    11 allocations
Anyhow           59 ns     9 allocations
Exn              91 ns    26 allocations
error-stack     137 ns    37 allocations
rootcause       176 ns    35 allocations
```

### Static text

```text
thiserror       2.6 ns     0 allocations
SNAFU           3.0 ns     0 allocations
Eros             39 ns     3 allocations
Er               48 ns    16 allocations
Anyhow           60 ns     9 allocations
Exn              93 ns    26 allocations
error-stack     131 ns    37 allocations
rootcause       178 ns    35 allocations
```

### Formatted Strings

```text
Eros             91 ns    12 allocations
thiserror       101 ns     9 allocations
SNAFU           106 ns     9 allocations
Er              116 ns    25 allocations
Anyhow          117 ns    18 allocations
Exn             149 ns    35 allocations
error-stack     205 ns    46 allocations
rootcause       243 ns    44 allocations
```

## Hundred empty errors

One `TopErr(pub u32)` with a hundred unit errors underneath. `er_new!` gets an iterator of known failures, `er_all!` gets Results to check. A `Vec<Unit>` is cheap here because a unit struct takes up zero bytes.

```text
SNAFU Vec        0.7 ns     0 allocations
thiserror Vec    0.7 ns     0 allocations
Er, er_new!      334 ns     1 allocation
Er, er_all!      456 ns     7 allocations
Exn             1040 ns   108 allocations
rootcause       3980 ns   304 allocations
error-stack     4176 ns   411 allocations
```

## Compile time

Because you want to make many many error types with Er you think "wow compile times must be TERRIBLE". With a mix of unit structs, 2 field structs and 2 variant enums with one function per error:

```text
Cold build (deps + 10 errors):
thiserror    1223 ms
SNAFU        1751 ms
Er           1922 ms

10 errors (check / build):
thiserror      41 ms /   48 ms
Er             43 ms /   50 ms
SNAFU          54 ms /   64 ms

100 errors (check / build):
thiserror      89 ms /  113 ms
Er             99 ms /  125 ms
SNAFU         198 ms /  233 ms

500 errors (check / build):
thiserror     289 ms /  381 ms
Er            349 ms /  432 ms
SNAFU         967 ms / 1214 ms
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

Er 0.10.2, thiserror 2.0.21, SNAFU 0.9.2, Anyhow 1.0.105, Exn 0.3.1, Eros 0.8.0, rootcause 0.13.0, error-stack 0.8.0.
