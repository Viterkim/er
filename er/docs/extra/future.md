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

## Fix wrap / std_error, even though its a really rare edge case

Right now `.er()` and `.er_add(wrapped)` just box a `std_error` Wrap, so with `output = report` the log looks fine while `.er_find()` completely misses the errors inside it. Having to remember `.er_tree()` first is still a cope solution that sucks.

Tried a bunch of ways to unwrap it automatically and every one of them broke something else. Checking `source()` on the way in called it on every ordinary error, the `Unpin` trick broke `.er_add(SendError(wrapped))`, and checking while walking slowed down walking ordinary errors by 39% and broke once a sibling got added. Leaving it alone for now.
