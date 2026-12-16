//! Clock control for tests, shaped like the Ruby
//! [`timecop`](https://github.com/travisjeffery/timecop) gem.
//!
//! [`freeze`] pins [`now`] to one instant for the current thread, while
//! [`travel`] shifts [`now`] by a duration. Both restore the previous state on
//! return, including when the closure panics. [`FixedClock`] gives code an
//! explicit, injectable [`Clock`] without touching thread-local state.
//!
//! ```
//! use chrono::{Duration, TimeZone, Utc};
//! use timecop::{freeze, now, travel, Clock, FixedClock};
//!
//! let instant = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap();
//! assert_eq!(freeze(instant, || now()), instant);
//!
//! let shifted = travel(Duration::hours(1), || now());
//! assert!(shifted > Utc::now());
//!
//! let mut clock = FixedClock::new(instant);
//! clock.advance(Duration::minutes(5));
//! assert_eq!(clock.now(), instant + Duration::minutes(5));
//! assert_eq!(Clock::now(&clock), clock.now());
//! ```
//!
//! # Limits
//!
//! - Overrides are thread-local only. Other threads continue to see real time
//!   unless they call `freeze` or `travel` themselves.
//! - `travel` is relative to the real system clock, not to an outer frozen or
//!   travelled mode. Nested calls: the innermost mode wins until it returns.
//! - UTC only; local time zones, time-zone databases, and async task migration
//!   are not handled. Use `FixedClock` with dependency injection in async code.
//! - `FixedClock::advance` leaves the instant unchanged if the addition would
//!   overflow `DateTime<Utc>`. `travel` saturates at the chrono range instead
//!   of panicking.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::cell::RefCell;

use chrono::{DateTime, Duration, Utc};

/// A source of the current UTC instant.
pub trait Clock: Send + Sync {
    /// Current UTC instant according to this clock.
    fn now(&self) -> DateTime<Utc>;
}

/// The real system clock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// An explicit clock whose instant can be set or advanced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedClock {
    now: DateTime<Utc>,
}

impl FixedClock {
    /// Create a fixed clock at `now`.
    pub fn new(now: DateTime<Utc>) -> Self {
        Self { now }
    }

    /// Replace the current instant.
    pub fn set(&mut self, now: DateTime<Utc>) {
        self.now = now;
    }

    /// Advance the current instant by `by`. Negative durations move backwards;
    /// an addition that would overflow leaves the clock unchanged.
    pub fn advance(&mut self, by: Duration) {
        if let Some(next) = self.now.checked_add_signed(by) {
            self.now = next;
        }
    }

    /// Current instant.
    pub fn now(&self) -> DateTime<Utc> {
        self.now
    }
}

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        FixedClock::now(self)
    }
}

#[derive(Debug, Clone)]
enum Mode {
    Frozen(DateTime<Utc>),
    Travel(Duration),
}

thread_local! {
    static MODES: RefCell<Vec<Mode>> = const { RefCell::new(Vec::new()) };
}

struct ModeGuard;

impl ModeGuard {
    fn push(mode: Mode) -> Self {
        MODES.with(|modes| modes.borrow_mut().push(mode));
        Self
    }
}

impl Drop for ModeGuard {
    fn drop(&mut self) {
        MODES.with(|modes| {
            modes.borrow_mut().pop();
        });
    }
}

fn active_mode() -> Option<Mode> {
    MODES.with(|modes| modes.borrow().last().cloned())
}

/// Current UTC instant, respecting any thread-local `freeze` or `travel`.
pub fn now() -> DateTime<Utc> {
    match active_mode() {
        Some(Mode::Frozen(instant)) => instant,
        Some(Mode::Travel(by)) => match Utc::now().checked_add_signed(by) {
            Some(instant) => instant,
            None if by < Duration::zero() => DateTime::<Utc>::MIN_UTC,
            None => DateTime::<Utc>::MAX_UTC,
        },
        None => Utc::now(),
    }
}

/// Run `f` with [`now`] pinned to `at` on the current thread.
///
/// The previous mode is restored when `f` returns or panics.
pub fn freeze<T>(at: DateTime<Utc>, f: impl FnOnce() -> T) -> T {
    let _guard = ModeGuard::push(Mode::Frozen(at));
    f()
}

/// Run `f` with [`now`] shifted by `by` from the real system clock on the
/// current thread.
///
/// The previous mode is restored when `f` returns or panics.
pub fn travel<T>(by: Duration, f: impl FnOnce() -> T) -> T {
    let _guard = ModeGuard::push(Mode::Travel(by));
    f()
}

/// Whether the current thread has an active `freeze` or `travel` override.
pub fn is_frozen() -> bool {
    MODES.with(|modes| !modes.borrow().is_empty())
}
