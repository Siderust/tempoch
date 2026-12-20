// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! [`TimeSeries`] — exact-step iterator over `Time<S, F>`.
//!
//! Generates a uniform sequence of typed instants over a half-open range
//! `[start, end)` with an [`crate::ExactDuration`] step. It uses the same
//! scale and format tags as [`crate::Period`]. The step is exact in
//! nanoseconds; the produced `Time<S, F>` values inherit split-f64 storage of
//! `Time<S, F>`. Both constructors accept either direction. A descending
//! sequence includes start and excludes end. Equal endpoints are empty.
//! Bounds are compared as stored, without snapping the endpoint to a
//! nanosecond. Even a nonempty sub-nanosecond span includes its start.
//!
//! The supported domain is finite coordinates within ±2^55 seconds of the
//! origin, span at most 2^53 seconds and at most usize::MAX samples.
//! Both limits apply to the unrounded split values.
//! This keeps integer second offsets exact in binary64 and residuals below
//! 16 seconds. Their rounding errors are below 0.001 ns. Comparisons closer
//! than this tolerance use the actual split representation of each sample.
//!
//! # Examples
//!
//! ```
//! use tempoch_core::{ExactDuration, Time, TimeSeries, TT};
//! use tempoch_core::qtty::Second;
//!
//! let start = Time::<TT>::from_raw_j2000_seconds(Second::new(0.0)).unwrap();
//! let end = Time::<TT>::from_raw_j2000_seconds(Second::new(10.0)).unwrap();
//! let series = TimeSeries::new(start, end, ExactDuration::SECOND).unwrap();
//! assert_eq!(series.count(), 10);
//! ```

use crate::format::TimeFormat;
use crate::foundation::duration::{DurationError, ExactDuration, NANOS_PER_SECOND};
use crate::model::scale::CoordinateScale;
use crate::model::time::Time;
use crate::qtty::Second;
use affn::algebra::SplitQuantity;

const MAX_SPAN_SECONDS: i128 = 1 << 53;
const MAX_COORDINATE: Second = Second::new((1_u64 << 55) as f64);

/// Error returned when a [`TimeSeries`] cannot be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSeriesError {
    /// Step was zero — the iterator would not terminate.
    ZeroStep,
    /// The step points away from the endpoint.
    EmptyForwardRange,
    /// The coordinates, span or sample count exceed the supported domain.
    DurationOverflow,
}

impl core::fmt::Display for TimeSeriesError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ZeroStep => f.write_str("TimeSeries step must be non-zero"),
            Self::EmptyForwardRange => f.write_str("TimeSeries step points away from end"),
            Self::DurationOverflow => {
                f.write_str("TimeSeries coordinate, span or sample count exceeds capacity")
            }
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for TimeSeriesError {}

impl From<DurationError> for TimeSeriesError {
    fn from(_: DurationError) -> Self {
        Self::DurationOverflow
    }
}

/// Half-open iterator `[start, end)` stepping by an [`ExactDuration`].
///
/// Iteration is **deterministic by index**: the `n`th item is
/// `start.add_exact(step * n)` computed in i128 nanoseconds, NOT by repeated
/// addition. This avoids accumulating split-f64 drift over long ranges.
#[derive(Debug, Clone)]
pub struct TimeSeries<S: CoordinateScale, F: TimeFormat = crate::format::J2000s> {
    start: Time<S, F>,
    step_nanos: i128,
    /// Items already produced.
    cursor: u64,
    /// Total number of items in this series (precomputed).
    len: u64,
}

impl<S: CoordinateScale, F: TimeFormat> TimeSeries<S, F> {
    /// Sample from start toward (but excluding) end. Rejects zero steps,
    /// mismatched directions and ranges outside the module limits.
    pub fn new(
        start: Time<S, F>,
        end: Time<S, F>,
        step: ExactDuration,
    ) -> Result<Self, TimeSeriesError> {
        if step.is_zero() {
            return Err(TimeSeriesError::ZeroStep);
        }
        for point in [start, end] {
            let (hi, lo) = point.raw_seconds_pair();
            if !hi.is_finite()
                || !lo.is_finite()
                || (hi, lo) > (MAX_COORDINATE, Second::new(0.))
                || (hi, lo) < (-MAX_COORDINATE, Second::new(0.))
            {
                return Err(TimeSeriesError::DurationOverflow);
            }
        }
        let reverse = step.is_negative();
        if start != end && (end < start) != reverse {
            return Err(TimeSeriesError::EmptyForwardRange);
        }
        // diff_exact subtracts both words before rounding once to nanoseconds.
        // That projection locates the last candidate, but cannot distinguish
        // a span at the domain limit from one a fraction of a ns beyond it.
        let span = end.diff_exact(start)?.as_nanos_i128().unsigned_abs();
        let limit = (MAX_SPAN_SECONDS * NANOS_PER_SECOND) as u128;
        let (lower, upper) = if reverse { (end, start) } else { (start, end) };
        if span > limit || (span == limit && Self::exceeds_span_limit(lower, upper)) {
            return Err(TimeSeriesError::DurationOverflow);
        }
        let step_nanos = step.as_nanos_i128();
        let stride = step_nanos.unsigned_abs();
        // Only the last grid point at or below the rounded span can be
        // ambiguous. Test that point against the unrounded split endpoint.
        let index = span / stride;
        let offset = index as i128 * step_nanos;
        let last = Self::sample(start, offset);
        let inside = if reverse { last > end } else { last < end };
        let count = index + u128::from(inside);
        let len = usize::try_from(count).map_err(|_| TimeSeriesError::DurationOverflow)? as u64;
        Ok(Self {
            start,
            step_nanos,
            cursor: 0,
            len,
        })
    }

    fn exceeds_span_limit(lower: Time<S, F>, upper: Time<S, F>) -> bool {
        let (a, b) = upper.raw_seconds_pair();
        let (c, d) = lower.raw_seconds_pair();
        // Find the sign of (a + b) - (c + d) - limit exactly. Grow a
        // non-overlapping expansion from least to most significant word.
        // Each compensated sum retains its error for subsequent cancellation.
        let mut words = [Second::new(0.0); 5];
        for (i, mut carry) in [a, b, -c, -d, -Second::new(MAX_SPAN_SECONDS as f64)]
            .into_iter()
            .enumerate()
        {
            for word in &mut words[..i] {
                (carry, *word) = SplitQuantity::new(carry, *word).pair();
            }
            words[i] = carry;
        }
        words
            .into_iter()
            .rev()
            .find(|word| word.value() != 0.0)
            .is_some_and(|word| word.value() > 0.0)
    }

    fn sample(start: Time<S, F>, offset: i128) -> Time<S, F> {
        if offset == 0 {
            return start;
        }
        // Add the exactly representable whole seconds to the high word
        // before combining residuals. Adding them to the low word first
        // would discard the start phase at large offsets.
        let (hi, lo) = start.raw_seconds_pair();
        let whole = Second::new((offset / 1_000_000_000) as f64);
        let fraction = Second::new((offset % 1_000_000_000) as f64 * 1e-9);
        let (sum, error) = SplitQuantity::new(hi, whole).pair();
        Time::from_split(sum, (error + lo) + fraction)
    }

    /// Build a series allowing reverse iteration via a negative step.
    /// Range semantics: items satisfy `step > 0 ⇒ start + k·step < end`, or
    /// `step < 0 ⇒ start + k·step > end`.
    pub fn new_with_step(
        start: Time<S, F>,
        end: Time<S, F>,
        step: ExactDuration,
    ) -> Result<Self, TimeSeriesError> {
        Self::new(start, end, step)
    }

    /// Number of items remaining in the series.
    #[inline]
    pub fn remaining(&self) -> u64 {
        self.len.saturating_sub(self.cursor)
    }

    /// Total number of items in the series (independent of cursor).
    #[inline]
    pub fn len_total(&self) -> u64 {
        self.len
    }

    /// True iff this series has produced all items.
    #[inline]
    pub fn is_exhausted(&self) -> bool {
        self.cursor >= self.len
    }

    /// The `n`th item, computed from `start` (NOT by repeated addition).
    /// Returns None only for indices outside the original series.
    pub fn nth_item(&self, n: u64) -> Option<Time<S, F>> {
        // Construction bounds every in-range product by the span.
        (n < self.len).then(|| Self::sample(self.start, i128::from(n) * self.step_nanos))
    }
}

impl<S: CoordinateScale, F: TimeFormat> Iterator for TimeSeries<S, F> {
    type Item = Time<S, F>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.is_exhausted() {
            return None;
        }
        let item = self.nth_item(self.cursor)?;
        self.cursor += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.remaining();
        let cap = remaining as usize;
        (cap, Some(cap))
    }

    fn count(self) -> usize {
        self.remaining() as usize
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.cursor = self.cursor.saturating_add(n as u64).min(self.len);
        self.next()
    }
}

impl<S: CoordinateScale, F: TimeFormat> ExactSizeIterator for TimeSeries<S, F> {}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{Time, TT};

    fn t(s: f64) -> Time<TT> {
        Time::<TT>::from_raw_j2000_seconds(Second::new(s)).unwrap()
    }

    #[test]
    fn ten_second_series() {
        let s = TimeSeries::new(t(0.0), t(10.0), ExactDuration::SECOND).unwrap();
        assert_eq!(s.len_total(), 10);
        assert_eq!(s.count(), 10);
    }

    #[test]
    fn zero_step_rejected() {
        assert!(matches!(
            TimeSeries::new(t(0.0), t(10.0), ExactDuration::ZERO),
            Err(TimeSeriesError::ZeroStep)
        ));
    }

    #[test]
    fn empty_forward_range_rejected() {
        assert!(matches!(
            TimeSeries::new(t(10.0), t(0.0), ExactDuration::SECOND),
            Err(TimeSeriesError::EmptyForwardRange)
        ));
    }

    #[test]
    fn empty_zero_span_returns_empty() {
        let s = TimeSeries::new(t(5.0), t(5.0), ExactDuration::SECOND).unwrap();
        assert_eq!(s.len_total(), 0);
        assert_eq!(s.count(), 0);
    }

    #[test]
    fn half_open_excludes_endpoint() {
        let s = TimeSeries::new(t(0.0), t(3.0), ExactDuration::SECOND).unwrap();
        let items: Vec<_> = s.collect();
        assert_eq!(items.len(), 3);
        // Last item should be at t=2 s, not t=3.
        let last = items.last().unwrap();
        let secs = (last.raw_seconds_pair().0 + last.raw_seconds_pair().1).value();
        assert!((secs - 2.0).abs() < 1e-9);
    }

    #[test]
    fn non_dividing_step_yields_ceiling_count() {
        // [0, 3.5) step 1 s → 4 samples at 0, 1, 2, 3
        let s = TimeSeries::new(t(0.0), t(3.5), ExactDuration::SECOND).unwrap();
        assert_eq!(s.len_total(), 4);
    }

    #[test]
    fn nth_item_is_deterministic() {
        let s = TimeSeries::new(t(0.0), t(100.0), ExactDuration::SECOND).unwrap();
        let got = s.nth_item(50).unwrap();
        let secs = (got.raw_seconds_pair().0 + got.raw_seconds_pair().1).value();
        assert!((secs - 50.0).abs() < 1e-9);
        assert!(s.nth_item(100).is_none());
    }

    #[test]
    fn reverse_step_iterates_downward() {
        let s =
            TimeSeries::new_with_step(t(10.0), t(0.0), ExactDuration::from_nanos(-1_000_000_000))
                .unwrap();
        assert_eq!(s.len_total(), 10);
        let items: Vec<_> = s.collect();
        let first = items.first().unwrap();
        let last = items.last().unwrap();
        let first_s = (first.raw_seconds_pair().0 + first.raw_seconds_pair().1).value();
        let last_s = (last.raw_seconds_pair().0 + last.raw_seconds_pair().1).value();
        assert!((first_s - 10.0).abs() < 1e-9);
        assert!((last_s - 1.0).abs() < 1e-9);
    }

    #[test]
    fn skip_via_nth() {
        let mut s = TimeSeries::new(t(0.0), t(10.0), ExactDuration::SECOND).unwrap();
        let third = s.nth(2).unwrap();
        let secs = (third.raw_seconds_pair().0 + third.raw_seconds_pair().1).value();
        assert!((secs - 2.0).abs() < 1e-9);
    }

    /// Iterate 100 items and verify each matches `nth_item` exactly (no drift).
    #[test]
    fn no_drift_versus_nth_item() {
        let series = TimeSeries::new(t(0.0), t(100.0), ExactDuration::SECOND).unwrap();
        let items: Vec<_> = series.collect();
        let fresh = TimeSeries::new(t(0.0), t(100.0), ExactDuration::SECOND).unwrap();
        for (i, item) in items.iter().enumerate() {
            let direct = fresh.nth_item(i as u64).unwrap();
            let a = (item.raw_seconds_pair().0 + item.raw_seconds_pair().1).value();
            let b = (direct.raw_seconds_pair().0 + direct.raw_seconds_pair().1).value();
            assert_eq!(
                a, b,
                "iterator vs nth_item mismatch at index {i}: {a} vs {b}"
            );
        }
    }

    /// Out-of-bounds `nth_item` returns None.
    #[test]
    fn nth_item_out_of_bounds_is_none() {
        let s = TimeSeries::new(t(0.0), t(10.0), ExactDuration::SECOND).unwrap();
        assert_eq!(s.len_total(), 10);
        assert!(s.nth_item(10).is_none(), "expected None at len boundary");
        assert!(s.nth_item(100).is_none(), "expected None well past end");
    }

    #[test]
    fn split_grid_membership() {
        for direction in [-1, 1] {
            let start = t(1e16);
            for (ns, count) in [(0.01, 1), (0.99, 1), (1., 1), (1.01, 2), (4.1, 5)] {
                let end = Time::try_from_raw_j2000_seconds_split(
                    Second::new(1e16),
                    Second::new(direction as f64 * ns * 1e-9),
                )
                .unwrap();
                let mut series =
                    TimeSeries::new(start, end, ExactDuration::from_nanos(direction)).unwrap();
                assert_eq!(series.len(), count);
                for i in 0..count {
                    assert_eq!(series.clone().count(), count - i);
                    assert_eq!(series.size_hint(), (count - i, Some(count - i)));
                    let sample = series.next().unwrap();
                    assert_eq!(sample, series.nth_item(i as u64).unwrap());
                    assert_eq!(
                        sample.diff_exact(start).unwrap().as_nanos_i128(),
                        direction * i as i128
                    );
                    assert!(if direction < 0 {
                        sample > end
                    } else {
                        sample < end
                    });
                }
                assert_eq!(series.remaining(), 0);
            }
        }
    }

    #[test]
    fn capacity_and_exhaustion() {
        let end = t(0.).add_exact(ExactDuration::from_nanos(3));
        assert_eq!(
            TimeSeries::new(t(0.), end, ExactDuration::NANOSECOND)
                .unwrap()
                .len(),
            3
        );
        for end in [f64::INFINITY, 1e30, 2e10] {
            assert!(TimeSeries::new(t(0.), t(end), ExactDuration::NANOSECOND).is_err());
        }
        let wide = TimeSeries::new(t(0.), t(5.), ExactDuration::NANOSECOND);
        assert_eq!(wide.is_ok(), usize::BITS >= 64);
        let mut s = TimeSeries::new(t(1.), t(0.), ExactDuration::MIN).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s.nth(usize::MAX), None);
        assert_eq!(s.next(), None);
        assert_eq!(s.remaining(), 0);
    }
    fn split(hi: f64, lo: f64) -> Time<TT> {
        Time::try_from_raw_j2000_seconds_split(Second::new(hi), Second::new(lo)).unwrap()
    }

    #[test]
    fn distinct_high_words_keep_the_low_word_in_the_count() {
        let half = 1_u64 << 52;
        let base = (2 * half - 2) * 8;
        // A scalar difference would lose two complete 125 ms samples.
        for sign in [-1, 1] {
            let start = split(-(half as f64), -0.125);
            for (extra, count) in [(-0.25e-9, base + 2), (0., base + 2), (0.25e-9, base + 3)] {
                let end = split((half - 2) as f64, 0.125 + extra);
                let (a, b) = if sign > 0 { (start, end) } else { (end, start) };
                let step = ExactDuration::from_nanos(sign * 125_000_000);
                let series = TimeSeries::new(a, b, step);
                let Ok(len) = usize::try_from(count) else {
                    assert!(matches!(series, Err(TimeSeriesError::DurationOverflow)));
                    continue;
                };
                let mut series = series.unwrap();
                assert_eq!(series.len_total(), count);
                assert_eq!(series.clone().count(), len);
                let last = series.nth(len - 1).unwrap();
                assert!(if sign > 0 { last < b } else { last > b });
                assert_eq!(series.next(), None);
                assert_eq!(series.remaining(), 0);
            }
        }
    }

    #[test]
    fn split_domain_limits_are_not_rounded_to_nanoseconds() {
        let half = (1_u64 << 52) as f64;
        for sign in [-1, 1] {
            let step = ExactDuration::from_nanos(sign * (1_i128 << 52) * 1_000_000_000);
            let start = split(-half, 0.125);
            for extra in [-0.25e-9, 0., 0.25e-9] {
                let end = split(half, 0.125 + extra);
                let (a, b) = if sign > 0 { (start, end) } else { (end, start) };
                let series = TimeSeries::new(a, b, step);
                if extra > 0. {
                    assert!(matches!(series, Err(TimeSeriesError::DurationOverflow)));
                } else {
                    assert_eq!(series.unwrap().len(), 2);
                }
            }
            let limit = sign as f64 * (1_u64 << 55) as f64;
            assert_eq!(TimeSeries::new(t(limit), t(limit), step).unwrap().len(), 0);
            let outside = split(limit, sign as f64 * 0.25e-9);
            assert!(matches!(
                TimeSeries::new(outside, outside, step),
                Err(TimeSeriesError::DurationOverflow)
            ));
        }
    }

    #[test]
    fn span_limit_preserves_residual_after_high_word_cancellation() {
        let end = split((1_u64 << 53) as f64, -0.25);
        for residual in [-1e-20, 0., 1e-20] {
            let start = split(-0.25, residual);
            let series = TimeSeries::new(start, end, ExactDuration::MAX);
            assert_eq!(series.is_ok(), residual >= 0.);
        }
    }

    #[test]
    fn distant_sample_keeps_start_phase() {
        let start =
            Time::<TT>::try_from_raw_j2000_seconds_split(Second::new(1e9), Second::new(1e-9))
                .unwrap();
        let s = TimeSeries::new(start, t(3e9), ExactDuration::SECOND).unwrap();
        assert_eq!(
            s.nth_item(1_000_000_000).unwrap().raw_seconds_pair().1,
            Second::new(1e-9)
        );
    }
}
