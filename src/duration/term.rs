// Copyright (c) 2016 The humantime Developers
// Modifications copyright (c) 2026 Sylvan Ravinet
//
// Ported from `humantime` 2.4.0's `src/duration.rs`
// (https://github.com/chronotope/humantime), and modified.
//
// Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
// http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
// <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
// option. This file may not be copied, modified, or distributed
// except according to those terms.

//! One `<number>[.<fraction>]<unit>` term, added to a running [`Duration`].

use std::time::Duration;

use super::error::DurationError as E;

/// Seconds (when `whole`) or nanoseconds in one of each unit.
fn unit_scale(unit: &str) -> Option<(bool, u64)> {
    Some(match unit {
        "nanos" | "nsec" | "ns" => (false, 1),
        "usec" | "us" | "µs" => (false, 1_000),
        "millis" | "msec" | "ms" => (false, 1_000_000),
        "seconds" | "second" | "secs" | "sec" | "s" => (true, 1),
        "minutes" | "minute" | "min" | "mins" | "m" => (true, 60),
        "hours" | "hour" | "hr" | "hrs" | "h" => (true, 3_600),
        "days" | "day" | "d" => (true, 86_400),
        "weeks" | "week" | "wk" | "wks" | "w" => (true, 604_800),
        "months" | "month" | "M" => (true, 2_630_016),
        "years" | "year" | "yr" | "yrs" | "y" => (true, 31_557_600),
        _ => return None,
    })
}

/// Nanoseconds in a second.
const NANOS: u64 = 1_000_000_000;

/// `a * b`, or [`E::NumberOverflow`].
pub(super) fn mul(a: u64, b: u64) -> Result<u64, E> {
    a.checked_mul(b).ok_or(E::NumberOverflow)
}

/// `a / b`, only when exact: a remainder is precision below a nanosecond.
fn div(a: u64, b: u64) -> Result<u64, E> {
    (a.checked_rem(b) == Some(0))
        .then(|| a.checked_div(b))
        .flatten()
        .ok_or(E::NumberOverflow)
}

/// Adds `sec` seconds and `nsec` nanoseconds to `out`.
fn add(out: &mut Duration, sec: u64, nsec: u64) -> Result<(), E> {
    let nsec = nsec
        .checked_add(u64::from(out.subsec_nanos()))
        .ok_or(E::NumberOverflow)?;
    let sec = sec
        .checked_add(nsec / NANOS)
        .and_then(|s| s.checked_add(out.as_secs()))
        .ok_or(E::NumberOverflow)?;
    let nsec = u32::try_from(nsec % NANOS).ok().ok_or(E::NumberOverflow)?;
    *out = Duration::new(sec, nsec);
    Ok(())
}

/// Adds `n[.num/den]` of the unit `src[start..end]` to `out`.
pub(super) fn add_term(
    src: &str,
    (start, end): (usize, usize),
    n: u64,
    frac: Option<(u64, u64)>,
    out: &mut Duration,
) -> Result<(), E> {
    let unit = src.get(start..end).unwrap_or_default();
    let (whole, scale) = unit_scale(unit).ok_or_else(|| E::UnknownUnit {
        start,
        end,
        unit: unit.to_owned(),
        value: n,
    })?;
    let v = mul(n, scale)?;
    if whole { add(out, v, 0) } else { add(out, 0, v) }?;
    let Some((num, den)) = frac else { return Ok(()) };
    match (whole, scale) {
        (false, 1) => Err(E::NumberOverflow),
        (false, _) | (true, 1 | 60) => add(
            out,
            0,
            div(mul(num, mul(scale, if whole { NANOS } else { 1 })?)?, den)?,
        ),
        (true, _) => add(out, div(mul(num, scale)?, den)?, 0),
    }
}

#[cfg(test)]
mod spec {
    use std::time::Duration;

    use super::{E, add, div};

    #[test]
    fn divides_only_when_exact() {
        assert_eq!(div(1_500, 1_000).ok(), None);
        assert_eq!(div(1_500, 10), Ok(150));
    }

    #[test]
    fn carries_nanoseconds_into_seconds() {
        let mut out = Duration::new(1, 999_999_999);
        assert_eq!(add(&mut out, 0, 1), Ok(()));
        assert_eq!(out, Duration::from_secs(2));
        let mut max = Duration::new(u64::MAX, 999_999_999);
        assert_eq!(add(&mut max, 0, 1), Err(E::NumberOverflow));
    }
}
