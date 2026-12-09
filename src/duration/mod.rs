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

//! Human-readable [`Duration`] parsing for CLI options such as
//! `--retry-after`.
//!
//! This replaces the `humantime` crate, which is unmaintained
//! ([RUSTSEC-2026-0542]). It is a port of `humantime` 2.4.0's
//! `parse_duration` (MIT OR Apache-2.0, © The humantime Developers), so an
//! existing command line keeps its meaning: `0`, or one or more
//! `<number><unit>` terms summed, where a number may carry a fraction
//! (`1.5s`) and whitespace may sit anywhere between tokens (`1 h 30 min`).
//!
//! | unit | spellings |
//! |---|---|
//! | nanoseconds | `nanos`, `nsec`, `ns` |
//! | microseconds | `usec`, `us`, `µs` |
//! | milliseconds | `millis`, `msec`, `ms` |
//! | seconds | `seconds`, `second`, `secs`, `sec`, `s` |
//! | minutes | `minutes`, `minute`, `min`, `mins`, `m` |
//! | hours | `hours`, `hour`, `hr`, `hrs`, `h` |
//! | days | `days`, `day`, `d` |
//! | weeks | `weeks`, `week`, `wk`, `wks`, `w` |
//! | months (30.44 days) | `months`, `month`, `M` |
//! | years (365.25 days) | `years`, `year`, `yr`, `yrs`, `y` |
//!
//! One deliberate difference: where `humantime` panics because carried
//! nanoseconds overflow the seconds (`18446744073709551615s 999999999ns 1ns`),
//! this returns [`DurationError::NumberOverflow`].
//!
//! [RUSTSEC-2026-0542]: https://rustsec.org/advisories/RUSTSEC-2026-0542

use std::{iter::Peekable, str::CharIndices, time::Duration};

mod error;
mod term;

#[expect(
    clippy::module_name_repetitions,
    reason = "`DurationError` reads unambiguously where it is re-exported"
)]
pub use self::error::DurationError;
use self::{
    error::DurationError as E,
    term::{add_term, mul},
};

/// The value of an ASCII digit.
fn digit(c: char) -> Option<u64> {
    c.to_digit(10).map(u64::from)
}

/// Whether `c` may be part of a unit spelling.
const fn is_unit_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == 'µ'
}

/// Parses a human-readable duration such as `500ms`, `1.5s` or `1h 30min`.
///
/// # Errors
///
/// The [`DurationError`] `humantime::parse_duration` returns for the same
/// input.
#[expect(
    clippy::module_name_repetitions,
    reason = "keeps the name `humantime::parse_duration` callers already use"
)]
pub fn parse_duration(src: &str) -> Result<Duration, DurationError> {
    if src == "0" {
        return Ok(Duration::ZERO);
    }
    let mut it = src.char_indices().peekable();
    let mut n = first_digit(&mut it, src)?.ok_or(E::Empty)?;
    let mut out = Duration::ZERO;
    loop {
        // Integer part, then an optional fraction; whitespace is skipped.
        let mut frac = None;
        let mut off = pos(&mut it, src);
        while let Some((_, c)) = it.next() {
            if let Some(d) = digit(c) {
                n = n
                    .checked_mul(10)
                    .and_then(|x| x.checked_add(d))
                    .ok_or(E::NumberOverflow)?;
            } else if is_unit_char(c) {
                break;
            } else if c == '.' {
                frac = Some(fraction(&mut it, src, &mut off)?);
                break;
            } else if !c.is_whitespace() {
                return Err(E::InvalidCharacter(off));
            }
            off = pos(&mut it, src);
        }
        // Unit: letters up to a digit (next term), whitespace or the end.
        let start = off;
        let mut end = pos(&mut it, src);
        let mut next = None;
        while let Some((_, c)) = it.next() {
            if let Some(d) = digit(c) {
                next = Some(d);
                break;
            } else if c.is_whitespace() {
                break;
            } else if !is_unit_char(c) {
                return Err(E::InvalidCharacter(end));
            }
            end = pos(&mut it, src);
        }
        add_term(src, (start, end), n, frac, &mut out)?;
        n = match next {
            Some(d) => d,
            None => match first_digit(&mut it, src)? {
                Some(d) => d,
                None => return Ok(out),
            },
        };
    }
}

/// The input, by byte offset.
type Chars<'a> = Peekable<CharIndices<'a>>;

/// Byte offset of the next character, or the input's length.
fn pos(it: &mut Chars<'_>, src: &str) -> usize {
    it.peek().map_or(src.len(), |&(i, _)| i)
}

/// Skips whitespace to the first digit of a term; `None` at the end.
fn first_digit(
    it: &mut Chars<'_>,
    src: &str,
) -> Result<Option<u64>, DurationError> {
    let off = pos(it, src);
    for (_, c) in it.by_ref() {
        if let Some(d) = digit(c) {
            return Ok(Some(d));
        } else if !c.is_whitespace() {
            return Err(E::NumberExpected(off));
        }
    }
    Ok(None)
}

/// Reads the digits after `.` as `(numerator, denominator)`.
fn fraction(
    it: &mut Chars<'_>,
    src: &str,
    off: &mut usize,
) -> Result<(u64, u64), DurationError> {
    let (mut num, mut den, mut zeros) = (0_u64, 1_u64, true);
    while let Some((_, c)) = it.next() {
        if let Some(d) = digit(c) {
            zeros &= d == 0;
            den = mul(den, 10)?;
            if !zeros {
                num = mul(num, 10)?.checked_add(d).ok_or(E::NumberOverflow)?;
            }
        } else if is_unit_char(c) {
            break;
        } else if !c.is_whitespace() {
            return Err(E::InvalidCharacter(*off));
        }
        *off = pos(it, src);
    }
    if den == 1 { Err(E::InvalidCharacter(*off)) } else { Ok((num, den)) }
}

#[cfg(test)]
mod spec {
    use std::time::Duration;

    use super::{DurationError as E, parse_duration as p};

    const fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn accepts_every_spelling_humantime_2_4_accepted() {
        for (input, secs) in [
            ("2s", 2),
            ("2secs", 2),
            ("2 seconds", 2),
            ("3mins", 180),
            ("1hrs", 3_600),
            ("1 day", 86_400),
            ("1wk", 604_800),
            ("2wks", 1_209_600),
            ("1M", 2_630_016),
            ("1yr", 31_557_600),
            ("2yrs", 63_115_200),
            ("1 h 30 min", 5_400),
            ("  1h\t30m  ", 5_400),
            ("1h30m", 5_400),
        ] {
            assert_eq!(p(input), Ok(Duration::from_secs(secs)), "{input}");
        }
        assert_eq!(p("1nanos"), Ok(Duration::from_nanos(1)));
        assert_eq!(p("1µs"), Ok(Duration::from_micros(1)));
        assert_eq!(p("7millis"), Ok(ms(7)));
        assert_eq!(p("1 sec 2 ms"), Ok(ms(1_002)));
        assert_eq!(p("100ms\n"), Ok(ms(100)));
    }

    #[test]
    fn accepts_a_bare_zero_and_fractions() {
        assert_eq!(p("0"), Ok(Duration::ZERO));
        assert_eq!(p("1.5s"), Ok(ms(1_500)));
        assert_eq!(p("1.5 s"), Ok(ms(1_500)));
        assert_eq!(p("2.5min"), Ok(ms(150_000)));
        assert_eq!(p("0.25d"), Ok(Duration::from_secs(21_600)));
        assert_eq!(p("1.05ms"), Ok(Duration::from_micros(1_050)));
        assert_eq!(p("1.000000001s"), Ok(Duration::new(1, 1)));
    }

    #[test]
    fn refuses_with_humantimes_error_and_offset() {
        let unit = |start, end, unit: &str, value| E::UnknownUnit {
            start,
            end,
            unit: unit.into(),
            value,
        };
        for (input, err) in [
            ("", E::Empty),
            ("   ", E::Empty),
            ("10", unit(2, 2, "", 10)),
            ("00", unit(2, 2, "", 0)),
            ("1h30", unit(4, 4, "", 30)),
            ("1s 2", unit(4, 4, "", 2)),
            ("3fortnights", unit(1, 11, "fortnights", 3)),
            ("1S", unit(1, 2, "S", 1)),
            ("s", E::NumberExpected(0)),
            (".5s", E::NumberExpected(0)),
            ("+1s", E::NumberExpected(0)),
            ("1s -2s", E::NumberExpected(3)),
            ("1.", E::InvalidCharacter(1)),
            ("1s,2s", E::InvalidCharacter(2)),
            ("1sé", E::InvalidCharacter(2)),
            ("1５s", E::InvalidCharacter(1)),
        ] {
            assert_eq!(p(input), Err(err), "{input:?}");
        }
    }

    #[test]
    fn refuses_overflow_and_sub_nanosecond_precision() {
        for input in [
            "18446744073709551616ns",
            "18446744073709551615s 1s",
            "584942417355y",
            "0.5ns",
            "1.0000000001s",
            "0.0001us",
            // `humantime` 2.4.0 panics here; this port refuses instead.
            "18446744073709551615s 999999999ns 1ns",
        ] {
            assert_eq!(p(input), Err(E::NumberOverflow), "{input}");
        }
        assert_eq!(
            p("18446744073709551615ns"),
            Ok(Duration::new(18_446_744_073, 709_551_615)),
        );
    }
}
