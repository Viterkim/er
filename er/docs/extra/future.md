# Future ideas

## More convenient enum variant creation

Maybe generate a `config_err` module for `ConfigErr`

```rust
use config_err::*;

port.parse::<u16>().er(|_| invalid_port(port))?;
mode.parse::<bool>().er(|_| invalid_mode(mode))?;
```

but who would use that so whatever. and its more generated stuff.

And doing an alias to E with E::invalid_port() is the same, so eh.

## One allocation for a hundred errors

`er_all!` over a list puts every error in its own box, so 100 errors are 101 allocations. When they're all the same type they can sit in one Vec behind a single box, then it's 7 and making and dropping them is over 5 times cheaper.

Built it twice, both times it lost. Reading an error back out of the batch makes printing slower, so a list of 10 that you make and print once ends up 3% slower than just boxing them. Only really long lists win, and every ordinary `.er()` paid for those (410 to 429 instructions in a normal release build).
