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

//! [`DurationError`]: why a string is not a duration.

use derive_more::with_trait::{Display, Error};

/// Reason a string is not a duration; variants and messages are
/// `humantime::DurationError`'s.
#[derive(Clone, Debug, Display, Eq, Error, PartialEq)]
pub enum DurationError {
    /// A character no term may contain, at this byte offset.
    #[display("invalid character at {_0}")]
    InvalidCharacter(#[error(not(source))] usize),

    /// A character where a number was expected, at this byte offset.
    #[display("expected number at {_0}")]
    NumberExpected(#[error(not(source))] usize),

    /// A unit spelling this grammar does not know; empty when none was given.
    #[display("{}", unit_message(unit, *value))]
    UnknownUnit {
        /// Byte offset where the unit starts.
        start: usize,
        /// Byte offset where the unit ends.
        end: usize,
        /// The unit as written.
        unit: String,
        /// The integer part of the number before it.
        value: u64,
    },

    /// A value that does not fit, or is finer than a nanosecond.
    #[display(
        "number is too large or cannot be represented without a lack of \
         precision (values below 1ns are not supported)"
    )]
    NumberOverflow,

    /// The input holds no term at all.
    #[display("value was empty")]
    Empty,
}

/// [`DurationError::UnknownUnit`]'s message.
fn unit_message(unit: &str, value: u64) -> String {
    if unit.is_empty() {
        format!("time unit needed, for example {value}sec or {value}ms")
    } else {
        format!(
            "unknown time unit {unit:?}, supported units: ns, us/µs, ms, sec, \
             min, hours, days, weeks, months, years (and few variations)",
        )
    }
}

#[cfg(test)]
mod spec {
    use super::DurationError as E;

    #[test]
    fn displays_humantimes_messages() {
        let unit = |unit: &str| E::UnknownUnit {
            start: 0,
            end: 0,
            unit: unit.into(),
            value: 10,
        };
        assert_eq!(
            unit("").to_string(),
            "time unit needed, for example 10sec or 10ms",
        );
        assert!(unit("x").to_string().starts_with("unknown time unit \"x\","));
        assert_eq!(E::Empty.to_string(), "value was empty");
        assert_eq!(E::NumberExpected(3).to_string(), "expected number at 3");
        assert_eq!(
            E::InvalidCharacter(1).to_string(),
            "invalid character at 1",
        );
    }
}
