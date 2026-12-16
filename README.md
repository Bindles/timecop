# timecop

[![CI](https://github.com/Bindles/timecop/actions/workflows/ci.yml/badge.svg)](https://github.com/Bindles/timecop/actions/workflows/ci.yml)

Clock control for Rust tests.

**Ports:** the [`timecop`](https://github.com/travisjeffery/timecop) gem: a
thread-local `freeze` and `travel`, plus a `Clock` trait, `SystemClock` and
`FixedClock` for dependency injection.

Part of [#rustports](https://github.com/Bindles/bindles#rust-ports-rustports).

Online: [GitHub][port-repo] · [Docs][port-docs] ·
[How and why][port-blog] · [Map][port-map].

[port-repo]: https://github.com/Bindles/timecop
[port-docs]: https://bindles-rust-ports-7k5h3q.freebuff.site/docs/timecop
[port-blog]: https://bindles-rust-ports-7k5h3q.freebuff.site/blog/timecop-how-and-why
[port-map]: https://github.com/Bindles/bindles#rust-ports-rustports

## Install

Not on crates.io yet. Use a git dependency:

```toml
[dependencies]
timecop = { git = "https://github.com/Bindles/timecop" }
```

Default dependencies: `chrono`.

## Quick start

```rust
use chrono::{Duration, TimeZone, Utc};
use timecop::{freeze, now, travel, Clock, FixedClock};

let instant = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap();

// Pin the current thread to one instant.
assert_eq!(freeze(instant, || now()), instant);

// Shift the current thread's clock by a duration.
let shifted = travel(Duration::hours(1), || now());
assert!(shifted > Utc::now());

// Or inject an explicit clock without global state.
let mut clock = FixedClock::new(instant);
clock.advance(Duration::minutes(5));
assert_eq!(clock.now(), instant + Duration::minutes(5));
assert_eq!(Clock::now(&clock), clock.now());
```

## API

| Item | Purpose |
|---|---|
| `Clock` | `Send + Sync` trait with `now() -> DateTime<Utc>` |
| `SystemClock` | Zero-sized real clock; `Default`, `Copy` |
| `FixedClock` | Injectable clock with `new`, `set`, `advance` and `now` |
| `now()` | Current UTC instant, respecting thread-local `freeze`/`travel` |
| `freeze(at, f)` | Pin `now()` to `at` on this thread while `f` runs; restore on return or panic |
| `travel(by, f)` | Shift `now()` by `by` from the real system clock while `f` runs; restore on return or panic |
| `is_frozen()` | True while the current thread has a `freeze` or `travel` override |

## Behaviour notes

- Overrides are thread-local. Other threads see real time unless they set their
  own override. A panic inside `f` still restores the previous state through a
  guard's `Drop`, including when an inner `freeze`/`travel` panics inside an
  outer one: the outer mode resumes until its closure returns.
- `freeze` pins `now()` to the exact instant. `travel` computes
  `Utc::now() + by` from the real system clock, not from an outer frozen or
  travelled mode, saturating at the chrono range with no panic.
- Nested calls stack: the innermost `freeze` or `travel` wins, and the outer
  mode resumes when the inner call returns.
- `freeze` and `travel` return the closure result. `is_frozen()` is true for
  either mode, including while nested.
- `FixedClock::new` stores an instant; `set` replaces it; `advance` adds a
  duration (negative durations move backwards). If addition would overflow
  `DateTime<Utc>`, `advance` leaves the instant unchanged.
- `SystemClock` reads `Utc::now()` on every call.

## Divergences and limits

- UTC only. There is no local time-zone mocking, time-zone database, or
  date-parsing DSL like the Ruby gem's block helpers.
- Thread-local state does not follow a future across async worker threads. Use
  `FixedClock` and pass it explicitly in async code.
- No mock for `Instant` or timers; only wall-clock UTC.
- `FixedClock::advance` leaves the instant unchanged on overflow rather than
  returning an error.

## Tests

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

The suite covers freeze/travel, nesting and panic unwinding, thread isolation,
chrono overflow saturation, fixed clocks, system clock behavior and all mode
checks.

## License

MIT. See [LICENSE](LICENSE).
