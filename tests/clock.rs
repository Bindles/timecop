use std::panic::{catch_unwind, AssertUnwindSafe};
use std::thread;

use chrono::{DateTime, Duration, TimeZone, Utc};
use timecop::{freeze, is_frozen, now, travel, Clock, FixedClock, SystemClock};

fn ts() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
        .single()
        .expect("valid timestamp")
}

fn ts2() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2025, 6, 7, 8, 9, 10)
        .single()
        .expect("valid timestamp")
}

fn boom() {
    panic!("intentional panic");
}

fn default_value<T: Default>() -> T {
    T::default()
}

fn assert_close(actual: DateTime<Utc>, expected: DateTime<Utc>, tolerance_secs: i64) {
    let delta = (actual - expected).num_seconds().abs();
    assert!(
        delta <= tolerance_secs,
        "expected {actual} to be within {tolerance_secs}s of {expected} (delta {delta}s)"
    );
}

#[test]
fn freeze_pins_time_and_restores_afterwards() {
    let fixed = ts();
    assert!(!is_frozen());
    assert_eq!(freeze(fixed, now), fixed);
    assert!(!is_frozen());

    let before = Utc::now();
    let inside = freeze(fixed, || (now(), is_frozen(), now()));
    let after = Utc::now();
    assert_eq!(inside.0, fixed);
    assert_eq!(inside.2, fixed);
    assert!(inside.1);
    assert!(!is_frozen());
    assert!(now() >= before && now() <= after + Duration::seconds(2));
}

#[test]
fn freeze_preserves_return_value_and_nesting() {
    let first = ts();
    let second = ts2();
    let returned = freeze(first, || {
        assert_eq!(now(), first);
        assert!(is_frozen());
        let inner = freeze(second, || {
            assert_eq!(now(), second);
            assert!(is_frozen());
            99
        });
        assert_eq!(inner, 99);
        assert_eq!(now(), first);
        42
    });
    assert_eq!(returned, 42);
    assert!(!is_frozen());
    assert_ne!(now(), first);
}

#[test]
fn travel_moves_forward_backward_and_zero() {
    let before = Utc::now();
    let forward = travel(Duration::hours(2), now);
    let after = Utc::now();
    assert_close(forward, before + Duration::hours(2), 5);
    assert_close(forward, after + Duration::hours(2), 5);

    let before = Utc::now();
    let backward = travel(Duration::hours(-3), now);
    let after = Utc::now();
    assert_close(backward, before + Duration::hours(-3), 5);
    assert_close(backward, after + Duration::hours(-3), 5);

    let zero = travel(Duration::zero(), || (now(), is_frozen()));
    assert!(zero.1);
    assert_close(zero.0, Utc::now(), 5);
    assert!(!is_frozen());
}

#[test]
fn travel_inside_freeze_and_freeze_inside_travel_restore_outer_mode() {
    let frozen = ts();
    let before = Utc::now();
    freeze(frozen, || {
        let travelled = travel(Duration::minutes(30), now);
        assert_close(travelled, before + Duration::minutes(30), 5);
        assert_ne!(travelled, frozen);
        assert_eq!(now(), frozen);
        assert!(is_frozen());
    });
    assert!(!is_frozen());

    let before = Utc::now();
    travel(Duration::hours(1), || {
        let inside = freeze(frozen, now);
        assert_eq!(inside, frozen);
        let back = now();
        assert_close(back, before + Duration::hours(1), 5);
        assert!(is_frozen());
    });
    assert!(!is_frozen());
}

#[test]
fn nested_travel_uses_real_clock_and_restores_outer_offset() {
    let before = Utc::now();
    let outer = travel(Duration::hours(1), || {
        let inner = travel(Duration::minutes(-15), now);
        assert_close(inner, before + Duration::minutes(-15), 5);
        now()
    });
    assert_close(outer, Utc::now() + Duration::hours(1), 5);
    assert!(!is_frozen());
}

#[test]
fn panic_inside_freeze_restores_state() {
    let fixed = ts();
    let result = catch_unwind(AssertUnwindSafe(|| freeze(fixed, boom)));
    assert!(result.is_err());
    assert!(!is_frozen());
    assert_ne!(now(), fixed);
    assert_close(now(), Utc::now(), 5);
}

#[test]
fn panic_inside_nested_override_restores_outer_mode() {
    let outer = ts();
    let inner = ts2();
    let result = catch_unwind(AssertUnwindSafe(|| {
        freeze(outer, || {
            let inner_result = catch_unwind(AssertUnwindSafe(|| freeze(inner, boom)));
            assert!(inner_result.is_err());
            assert_eq!(now(), outer);
            assert!(is_frozen());
        });
    }));
    assert!(result.is_ok());
    assert!(!is_frozen());
    assert_ne!(now(), outer);
}

#[test]
fn panic_inside_travel_restores_state() {
    let result = catch_unwind(AssertUnwindSafe(|| travel(Duration::days(10), boom)));
    assert!(result.is_err());
    assert!(!is_frozen());
    assert_close(now(), Utc::now(), 5);
}

#[test]
fn other_threads_are_not_affected_by_current_thread_override() {
    let fixed = ts();
    freeze(fixed, || {
        let before = Utc::now();
        let child = thread::spawn(now).join().expect("thread joins");
        let after = Utc::now();
        assert!(child >= before - Duration::seconds(2));
        assert!(child <= after + Duration::seconds(2));
        assert_ne!(child, fixed);
        assert_eq!(now(), fixed);
    });
    assert!(!is_frozen());
}

#[test]
fn now_outside_override_matches_system_clock() {
    let before = Utc::now();
    let value = now();
    let after = Utc::now();
    assert!(value >= before && value <= after + Duration::seconds(2));
    assert_close(now(), SystemClock.now(), 3);
}

#[test]
fn fixed_clock_set_advance_and_trait() {
    let start = ts();
    let mut clock = FixedClock::new(start);
    assert_eq!(clock.now(), start);
    assert_eq!(Clock::now(&clock), start);

    clock.advance(Duration::minutes(5));
    assert_eq!(clock.now(), start + Duration::minutes(5));

    clock.advance(Duration::hours(-2));
    assert_eq!(
        clock.now(),
        start + Duration::minutes(5) - Duration::hours(2)
    );

    clock.advance(Duration::zero());
    assert_eq!(
        clock.now(),
        start + Duration::minutes(5) - Duration::hours(2)
    );

    let replacement = ts2();
    clock.set(replacement);
    assert_eq!(clock.now(), replacement);
    assert_eq!(Clock::now(&clock), replacement);

    let cloned = clock.clone();
    assert_eq!(cloned, clock);
    assert_ne!(cloned, FixedClock::new(start));

    let as_trait: Box<dyn Clock> = Box::new(FixedClock::new(start));
    assert_eq!(as_trait.now(), start);
}

#[test]
fn fixed_clock_advance_overflow_leaves_instant_unchanged() {
    let mut clock = FixedClock::new(DateTime::<Utc>::MAX_UTC);
    clock.advance(Duration::days(1));
    assert_eq!(clock.now(), DateTime::<Utc>::MAX_UTC);

    let mut clock = FixedClock::new(DateTime::<Utc>::MIN_UTC);
    clock.advance(Duration::days(-1));
    assert_eq!(clock.now(), DateTime::<Utc>::MIN_UTC);
}

#[test]
fn travel_extreme_offsets_saturate_without_panicking() {
    assert_eq!(travel(Duration::MAX, now), DateTime::<Utc>::MAX_UTC);
    assert_eq!(travel(Duration::MIN, now), DateTime::<Utc>::MIN_UTC);
}

#[test]
fn system_clock_is_default_and_near_real_time() {
    let clock = SystemClock;
    let default_clock: SystemClock = default_value();
    assert_eq!(clock, default_clock);
    let copy = clock;
    assert_eq!(copy, SystemClock);
    let before = Utc::now();
    let value = clock.now();
    let after = Utc::now();
    assert!(value >= before - Duration::seconds(2));
    assert!(value <= after + Duration::seconds(2));
    let _: Box<dyn Clock> = Box::new(SystemClock);
}

#[test]
fn is_frozen_tracks_every_mode() {
    assert!(!is_frozen());
    freeze(ts(), || {
        assert!(is_frozen());
        travel(Duration::seconds(1), || {
            assert!(is_frozen());
        });
        assert!(is_frozen());
    });
    assert!(!is_frozen());
    travel(Duration::seconds(1), || {
        assert!(is_frozen());
    });
    assert!(!is_frozen());
}
