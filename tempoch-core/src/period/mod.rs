// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Generic periods and interval-list operations.
//!
//! [`Interval`] is a half-open range `[start, end)` over any totally-ordered
//! instant type. It is parameterised on `T: Copy + PartialOrd` so that the
//! same type works for `Time<S, F>` on any axis and format as well as for
//! `chrono::DateTime<Utc>`.
//!
//! Canonical sets are sorted, nonempty components separated by strict gaps.
//! Empty intervals contribute nothing, even inside another component.
//! Touching intervals merge under union and have empty intersection.
//! Sorted scans are linear. Use the checked variants for external lists,
//! or [Interval::normalize] for arbitrary input order. All comparisons
//! must belong to a single ordered domain.

use core::fmt;

use alloc::vec::Vec;

use crate::Time;

mod error;
pub mod series;
pub use error::{InvalidIntervalError, PeriodListError};
pub use series::{TimeSeries, TimeSeriesError};

#[inline]
fn partial_max<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a >= b {
        a
    } else {
        b
    }
}

#[inline]
fn partial_min<T: PartialOrd + Copy>(a: T, b: T) -> T {
    if a <= b {
        a
    } else {
        b
    }
}

/// Half-open time interval `[start, end)`.
///
/// Equal bounds denote the empty set. Ordered infinities may delimit
/// unbounded intervals on axes supporting them. They are sentinel bounds,
/// outside the domain of civil and model-dependent conversions.
/// Use [Self::try_new] to replace a bound and [Self::start] / [Self::end]
/// to read it. For set operations all endpoints must be mutually comparable.
///
/// ```compile_fail
/// let mut p = tempoch_core::Interval::<i32>::new(0, 1);
/// p.start = 2;
/// ```
///
/// Half-open intervals are convenient for period arithmetic because adjacent
/// intervals such as `[a, b)` and `[b, c)` touch without overlapping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval<T: Copy + PartialOrd> {
    /// Inclusive lower bound.
    start: T,
    /// Exclusive upper bound.
    end: T,
}

impl<T> fmt::Display for Interval<T>
where
    T: Copy + PartialOrd + fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {})", self.start, self.end)
    }
}

/// Half-open time period on scale `S` with format `F`.
///
/// `F` defaults to [`J2000s`](crate::J2000s), just as for [`Time`]
/// and [`TimeSeries`]. This is solely an alias for an `Interval` of compensated
/// instants: no storage or interval arithmetic is duplicated.
///
/// ```
/// use tempoch_core::{JD, MJD, ModifiedJulianDate, Period, TT};
///
/// let p: Period<TT, MJD> = Period::try_new(
///     ModifiedJulianDate::<TT>::new(60_000.0),
///     ModifiedJulianDate::<TT>::new(60_001.0),
/// ).unwrap();
/// let jd: Period<TT, JD> = p.to::<JD>();
/// assert_eq!(jd.to::<MJD>(), p);
/// ```
///
/// UTC civil coordinates cannot be converted infallibly:
///
/// ```compile_fail
/// use tempoch_core::{JD, Period, Time, UTC};
/// let p = Period::<UTC>::new(Time::<UTC>::new(1.0), Time::<UTC>::new(2.0));
/// let _ = p.to::<JD>();
/// ```
pub type Period<S, F = crate::format::J2000s> = Interval<Time<S, F>>;

/// Conversions of a `Period` reuse exactly the conversion targets of `Time`.
impl<S: crate::model::scale::Scale, F: crate::format::TimeFormat> Interval<Time<S, F>> {
    fn converted<U: Copy + PartialOrd>(
        &self,
        start: U,
        end: U,
    ) -> Result<Interval<U>, crate::ConversionError> {
        let result =
            Interval::try_new(start, end).map_err(|_| crate::ConversionError::OutOfRange)?;
        if result.is_empty() != self.is_empty() {
            return Err(crate::ConversionError::OutOfRange);
        }
        Ok(result)
    }

    /// Convert both endpoints. Panics if the conversion reverses or collapses
    /// the interval. Use [Self::try_to] for checked output bounds.
    #[allow(private_bounds)]
    #[inline]
    pub fn to<T>(self) -> Interval<T::Output>
    where
        T: crate::InfallibleConversionTarget<S, F>,
        T::Output: Copy + PartialOrd,
    {
        self.converted(self.start.to::<T>(), self.end.to::<T>())
            .expect("conversion must preserve interval ordering")
    }

    /// Fallibly convert both endpoints, propagating conversion errors.
    #[allow(private_bounds)]
    #[inline]
    pub fn try_to<T>(self) -> Result<Interval<T::Output>, crate::ConversionError>
    where
        T: crate::ConversionTarget<S, F>,
        T::Output: Copy + PartialOrd,
    {
        self.converted(self.start.try_to::<T>()?, self.end.try_to::<T>()?)
    }

    /// Convert both endpoints using a shared, explicit time-data context.
    #[allow(private_bounds)]
    #[inline]
    pub fn to_with<T>(
        self,
        ctx: &crate::TimeContext,
    ) -> Result<Interval<T::Output>, crate::ConversionError>
    where
        T: crate::ContextConversionTarget<S, F>,
        T::Output: Copy + PartialOrd,
    {
        self.converted(self.start.to_with::<T>(ctx)?, self.end.to_with::<T>(ctx)?)
    }
}

impl<T: Copy + PartialOrd> Interval<T> {
    /// Inclusive lower bound.
    pub fn start(&self) -> T {
        self.start
    }
    /// Exclusive upper bound.
    pub fn end(&self) -> T {
        self.end
    }
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
    /// Half-open membership.
    pub fn contains(&self, value: T) -> bool {
        self.start <= value && value < self.end
    }
    /// Construct from known ordered endpoints.
    /// Panics on reversed or unordered inputs. Use [Self::try_new] for external data.
    pub fn new<S: Into<T>, E: Into<T>>(start: S, end: E) -> Self {
        Self::try_new(start, end).expect("interval requires start <= end")
    }

    /// Validating constructor: rejects `!(start <= end)` (e.g. reversed bounds or unordered floats such as NaN).
    ///
    /// Zero-length intervals where `start == end` are allowed.
    #[inline]
    pub fn try_new<S: Into<T>, E: Into<T>>(start: S, end: E) -> Result<Self, InvalidIntervalError> {
        let start = start.into();
        let end = end.into();
        if start <= end {
            Ok(Self { start, end })
        } else {
            Err(InvalidIntervalError::StartAfterEnd)
        }
    }

    // ── Pair operations ──────────────────────────────────────────────────────

    /// Set inclusion. Every interval contains the empty set.
    pub fn contains_interval(&self, other: &Self) -> bool {
        other.is_empty() || (self.start <= other.start && other.end <= self.end)
    }
    /// True exactly when the intersection has positive extent.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.intersection(other).is_some()
    }
    /// Components left after removing the other half-open interval.
    pub fn difference(&self, other: &Self) -> Vec<Self> {
        self.complement(core::slice::from_ref(other))
    }

    /// Overlap as a half-open range. Returns `None` if the intervals touch
    /// only at a point or do not overlap.
    #[inline]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let start = partial_max(self.start, other.start);
        let end = partial_min(self.end, other.end);
        if start < end {
            Some(Self::new(start, end))
        } else {
            None
        }
    }

    /// Canonical union of two intervals, with at most two components.
    #[inline]
    pub fn union(&self, other: &Self) -> Vec<Self> {
        if self.is_empty() || other.is_empty() {
            return Self::normalize(&[*self, *other]);
        }
        if self.start <= other.end && other.start <= self.end {
            vec![Self::new(
                partial_min(self.start, other.start),
                partial_max(self.end, other.end),
            )]
        } else if self.start <= other.start {
            vec![*self, *other]
        } else {
            vec![*other, *self]
        }
    }

    // ── Self-as-outer complement ─────────────────────────────────────────────

    /// Gaps inside `self` that are not covered by any interval in `periods`.
    ///
    /// `periods` must be sorted and non-overlapping
    /// (see [`Interval::validate`]). Intervals outside `self` are effectively
    /// ignored except for how they advance the internal cursor.
    #[inline]
    pub fn complement(&self, periods: &[Self]) -> Vec<Self> {
        self.try_complement(periods)
            .expect("expected sorted disjoint intervals")
    }

    /// Checked variant of [`complement`](Self::complement).
    ///
    /// Validates that `self` is well ordered and that `periods` is sorted,
    /// non-overlapping, and internally valid before computing the complement.
    #[inline]
    pub fn try_complement(&self, periods: &[Self]) -> Result<Vec<Self>, PeriodListError> {
        Self::try_difference_many(core::slice::from_ref(self), periods)
    }

    fn comparable(&self, other: &Self) -> bool {
        [self.start, self.end]
            .iter()
            .all(|v| v.partial_cmp(&other.start).is_some() && v.partial_cmp(&other.end).is_some())
    }

    // ── List operations (associated functions) ───────────────────────────────

    /// Check that a list is sorted, non-overlapping, and each `start <= end`.
    ///
    /// Touching intervals such as `[a, b)` followed by `[b, c)` are valid.
    pub fn validate(periods: &[Self]) -> Result<(), PeriodListError> {
        let mut prev: Option<Interval<T>> = None;
        for (i, period) in periods.iter().copied().enumerate() {
            if period
                .start
                .partial_cmp(&period.end)
                .is_none_or(|ordering| ordering == core::cmp::Ordering::Greater)
            {
                return Err(PeriodListError::InvalidInterval { index: i });
            }
            if period.is_empty() {
                continue;
            }
            if let Some(previous) = prev {
                if previous.end.partial_cmp(&period.start).is_none() {
                    return Err(PeriodListError::InvalidInterval { index: i });
                }
                if previous
                    .start
                    .partial_cmp(&period.start)
                    .is_none_or(|ordering| ordering == core::cmp::Ordering::Greater)
                {
                    return Err(PeriodListError::Unsorted { index: i });
                }
                if previous.end > period.start {
                    return Err(PeriodListError::Overlapping { index: i });
                }
            }
            prev = Some(period);
        }
        Ok(())
    }

    /// Intersection of two sorted, non-overlapping period lists. `O(n + m)`.
    pub fn intersect_many(a: &[Self], b: &[Self]) -> Vec<Self> {
        Self::try_intersect_many(a, b).expect("expected sorted disjoint intervals")
    }

    /// Checked intersection in O(n+m), merging touching output components.
    pub fn try_intersect_many(a: &[Self], b: &[Self]) -> Result<Vec<Self>, PeriodListError> {
        Self::validate(a)?;
        Self::validate(b)?;
        let mut out = Vec::new();
        let (mut i, mut j) = (0, 0);
        while i < a.len() && j < b.len() {
            let (x, y) = (a[i], b[j]);
            if x.is_empty() {
                i += 1;
                continue;
            }
            if y.is_empty() {
                j += 1;
                continue;
            }
            if !x.comparable(&y) {
                return Err(PeriodListError::InvalidInterval { index: j });
            }
            if let Some(piece) = x.intersection(&y) {
                Self::append(&mut out, piece)
            }
            if x.end <= y.end {
                i += 1
            } else {
                j += 1
            }
        }
        Ok(out)
    }

    /// Subtract sorted disjoint B from sorted disjoint A in O(n+m).
    /// A cut spanning multiple components is retained for the next component.
    pub fn try_difference_many(a: &[Self], b: &[Self]) -> Result<Vec<Self>, PeriodListError> {
        Self::validate(a)?;
        Self::validate(b)?;
        let mut out = Vec::new();
        let mut j = 0;
        for outer in a.iter().filter(|x| !x.is_empty()) {
            let mut cursor = outer.start;
            while let Some(cut) = b.get(j) {
                if cut.is_empty() {
                    j += 1;
                    continue;
                }
                if !outer.comparable(cut) {
                    return Err(PeriodListError::InvalidInterval { index: j });
                }
                if cut.start >= outer.end {
                    break;
                }
                if cut.start > cursor {
                    Self::append(&mut out, Self::new(cursor, cut.start))
                }
                if cut.end >= outer.end {
                    cursor = outer.end;
                    break;
                }
                cursor = partial_max(cursor, cut.end);
                j += 1;
            }
            if cursor < outer.end {
                Self::append(&mut out, Self::new(cursor, outer.end))
            }
        }
        Ok(out)
    }

    fn append(out: &mut Vec<Self>, piece: Self) {
        if let Some(last) = out.last_mut() {
            if piece.start <= last.end {
                last.end = partial_max(last.end, piece.end);
                return;
            }
        }
        out.push(piece)
    }

    /// Canonical union of arbitrary lists, O((n+m) log(n+m)).
    pub fn union_many(a: &[Self], b: &[Self]) -> Vec<Self> {
        Self::normalize(&[a, b].concat())
    }

    /// Sort and merge touching or overlapping components. Panics on
    /// incomparable endpoints. Use [Self::try_normalize] for external data.
    pub fn normalize(periods: &[Self]) -> Vec<Self> {
        Self::try_normalize(periods).expect("expected comparable endpoints")
    }

    /// Canonicalize an unordered list in O(n log n).
    pub fn try_normalize(periods: &[Self]) -> Result<Vec<Self>, PeriodListError> {
        let mut sorted: Vec<_> = periods
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, p)| !p.is_empty())
            .collect();
        let mut invalid = None;
        sorted.sort_unstable_by(|(i, a), (_, b)| {
            a.start.partial_cmp(&b.start).unwrap_or_else(|| {
                invalid = Some(*i);
                core::cmp::Ordering::Equal
            })
        });
        if let Some(index) = invalid {
            return Err(PeriodListError::InvalidInterval { index });
        }
        let mut out: Vec<Self> = Vec::new();
        for (index, p) in sorted {
            if out.last().is_some_and(|last| !last.comparable(&p)) {
                return Err(PeriodListError::InvalidInterval { index });
            }
            Self::append(&mut out, p);
        }
        Ok(out)
    }

    pub fn length<U>(&self) -> crate::qtty::Quantity<U>
    where
        T: core::ops::Sub<Output = crate::qtty::Quantity<U>>,
        U: crate::qtty::time::TimeUnit,
    {
        if self.is_empty() {
            return crate::qtty::Quantity::new(0.);
        }
        self.end - self.start
    }

    /// Backward-compatible alias for [`Self::length`].
    #[inline]
    pub fn duration<U>(&self) -> crate::qtty::Quantity<U>
    where
        T: core::ops::Sub<Output = crate::qtty::Quantity<U>>,
        U: crate::qtty::time::TimeUnit,
    {
        self.length()
    }
}

/// Gaps inside `outer` that are not covered by any interval in `periods`.
///
/// This is a free-function wrapper around [`Interval::complement`].  `periods`
/// must be sorted and non-overlapping (see [`Interval::validate`]).
///
/// # Example
///
/// ```
/// use tempoch_core::{complement_within, JulianDate, TT, Interval};
///
/// let outer = Interval::<JulianDate<TT>>::new(
///     JulianDate::new(2_451_545.0),
///     JulianDate::new(2_451_550.0),
/// );
/// let filled = vec![Interval::new(
///     JulianDate::new(2_451_546.0),
///     JulianDate::new(2_451_548.0),
/// )];
/// let gaps = complement_within(outer, &filled);
/// assert_eq!(gaps.len(), 2);
/// ```
#[inline]
pub fn complement_within<T: Copy + PartialOrd>(
    outer: Interval<T>,
    periods: &[Interval<T>],
) -> Vec<Interval<T>> {
    outer.complement(periods)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "serde")]
    use crate::format::JulianDate;
    use crate::format::{ModifiedJulianDate, MJD};
    use crate::qtty::Day;
    #[cfg(feature = "serde")]
    use crate::Time;
    use crate::TT;
    #[cfg(feature = "serde")]
    use serde::de::IntoDeserializer;
    #[cfg(feature = "serde")]
    use serde::Deserialize;
    #[cfg(feature = "serde")]
    use serde_json::json;

    #[test]
    fn empty_and_unbounded() {
        let all = Interval::<f64>::try_new(f64::NEG_INFINITY, f64::INFINITY).unwrap();
        let empty = Interval::<f64>::try_new(1., 1.).unwrap();
        assert!(!empty.contains(1.));
        assert_eq!(all.complement(&[empty]), vec![all]);
        assert!(empty.union(&empty).is_empty());
        assert_eq!(all.union(&empty), vec![all]);
        assert!(all.contains(0.));
        assert!(!all.contains(f64::INFINITY));
        let p = Period::<TT>::new(
            crate::Time::<TT>::new(f64::NEG_INFINITY),
            crate::Time::<TT>::new(f64::INFINITY),
        );
        assert_eq!(
            p.try_to::<MJD>().unwrap().end().raw().value(),
            f64::INFINITY
        );
    }
    #[test]
    #[should_panic(expected = "interval requires")]
    fn invalid_known_bounds() {
        Interval::<i32>::new(3, 2);
    }
    #[test]
    fn try_new_rejects_reversed() {
        assert_eq!(
            Interval::<f64>::try_new(2.0_f64, 1.0).unwrap_err(),
            InvalidIntervalError::StartAfterEnd
        );
    }

    #[test]
    fn try_new_rejects_nan() {
        assert!(Interval::<f64>::try_new(f64::NAN, 0.0).is_err());
    }

    #[test]
    fn intersection_half_open() {
        let a = Interval::<f64>::new(0.0_f64, 10.0);
        let b = Interval::<f64>::new(10.0, 20.0);
        assert!(a.intersection(&b).is_none());
        let c = Interval::<f64>::new(5.0_f64, 15.0);
        let x = a.intersection(&c).unwrap();
        assert_eq!(x.start, 5.0);
        assert_eq!(x.end, 10.0);
    }

    #[test]
    fn complement_covers_gaps() {
        let outer = Interval::<f64>::new(0.0_f64, 10.0);
        let inside = vec![
            Interval::<f64>::new(1.0_f64, 2.0),
            Interval::<f64>::new(4.0, 6.0),
        ];
        let gaps = outer.complement(&inside);
        assert_eq!(gaps.len(), 3);
        assert_eq!(gaps[0], Interval::<f64>::new(0.0, 1.0));
        assert_eq!(gaps[1], Interval::<f64>::new(2.0, 4.0));
        assert_eq!(gaps[2], Interval::<f64>::new(6.0, 10.0));
    }

    #[test]
    fn complement_ignores_periods_after_outer_interval() {
        let outer = Interval::<f64>::new(10.0_f64, 20.0);
        let inside = vec![Interval::<f64>::new(25.0_f64, 30.0)];

        assert_eq!(
            outer.complement(&inside),
            vec![Interval::<f64>::new(10.0, 20.0)]
        );
    }

    #[test]
    fn complement_clips_periods_spanning_outer_end() {
        let outer = Interval::<f64>::new(10.0_f64, 20.0);
        let inside = vec![Interval::<f64>::new(12.0_f64, 30.0)];

        assert_eq!(
            outer.complement(&inside),
            vec![Interval::<f64>::new(10.0, 12.0)]
        );
    }

    #[test]
    fn intersect_merge() {
        let a = vec![
            Interval::<f64>::new(0.0_f64, 5.0),
            Interval::<f64>::new(10.0, 15.0),
        ];
        let b = vec![Interval::<f64>::new(3.0_f64, 12.0)];
        let ix = Interval::intersect_many(&a, &b);
        assert_eq!(ix.len(), 2);
        assert_eq!(ix[0], Interval::<f64>::new(3.0, 5.0));
        assert_eq!(ix[1], Interval::<f64>::new(10.0, 12.0));
    }

    #[test]
    fn normalize_merges_overlap() {
        let input = vec![
            Interval::<f64>::new(5.0_f64, 8.0),
            Interval::<f64>::new(0.0, 3.0),
            Interval::<f64>::new(2.0, 6.0),
        ];
        let merged = Interval::normalize(&input);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0], Interval::<f64>::new(0.0, 8.0));
    }

    #[test]
    fn validate_detects_overlap() {
        let periods = vec![
            Interval::<f64>::new(0.0_f64, 5.0),
            Interval::<f64>::new(3.0, 8.0),
        ];
        assert_eq!(
            Interval::validate(&periods),
            Err(PeriodListError::Overlapping { index: 1 })
        );
    }

    #[test]
    fn period_accepts_typed_times() {
        let p = Period::<TT>::new(
            ModifiedJulianDate::<TT>::new(51_544.5).to_j2000s(),
            ModifiedJulianDate::<TT>::new(51_545.25).to_j2000s(),
        );
        assert_eq!(p.start.to::<MJD>().raw(), Day::new(51_544.5));
        assert_eq!(p.end.to::<MJD>().raw(), Day::new(51_545.25));
    }

    #[test]
    fn period_length_returns_seconds() {
        let p = Period::<TT>::new(
            ModifiedJulianDate::<TT>::new(51_544.5).to_j2000s(),
            ModifiedJulianDate::<TT>::new(51_544.75).to_j2000s(),
        );

        assert_eq!(p.length(), crate::qtty::Second::new(21_600.0));
    }

    #[test]
    fn period_length_returns_days_for_mjd() {
        let p = Period::<TT>::new(
            ModifiedJulianDate::<TT>::new(51_544.5),
            ModifiedJulianDate::<TT>::new(51_545.25),
        );

        assert_eq!(p.length(), Day::new(0.75));
    }

    #[test]
    fn display_invalid_interval_error() {
        let e = InvalidIntervalError::StartAfterEnd;
        assert!(e.to_string().contains("start"));
    }

    #[test]
    fn display_period_list_errors() {
        assert!(PeriodListError::InvalidInterval { index: 2 }
            .to_string()
            .contains("2"));
        assert!(PeriodListError::Unsorted { index: 3 }
            .to_string()
            .contains("3"));
        assert!(PeriodListError::Overlapping { index: 4 }
            .to_string()
            .contains("4"));
    }

    #[test]
    fn normalize_empty_returns_empty() {
        let result = Interval::<f64>::normalize(&[]);
        assert!(result.is_empty());
    }

    #[test]
    fn validate_detects_invalid_interval() {
        // Forge an internal invalid fixture to exercise defensive checks.
        let periods = vec![Interval::<f64> {
            start: 5.0,
            end: 1.0,
        }];
        assert_eq!(
            Interval::validate(&periods),
            Err(PeriodListError::InvalidInterval { index: 0 })
        );
    }

    #[test]
    fn validate_detects_unsorted() {
        let periods = vec![
            Interval::<f64>::new(5.0_f64, 8.0),
            Interval::<f64>::new(1.0_f64, 4.0),
        ];
        assert_eq!(
            Interval::validate(&periods),
            Err(PeriodListError::Unsorted { index: 1 })
        );
    }

    #[test]
    fn checked_complement_rejects_invalid_inputs() {
        let outer = Interval::<f64>::new(0.0_f64, 10.0);
        let periods = vec![
            Interval::<f64>::new(5.0_f64, 8.0),
            Interval::<f64>::new(1.0_f64, 4.0),
        ];
        assert_eq!(
            outer.try_complement(&periods),
            Err(PeriodListError::Unsorted { index: 1 })
        );

        let invalid_outer = Interval::<f64> {
            start: 10.,
            end: 0.,
        };
        assert_eq!(
            invalid_outer.try_complement(&[]),
            Err(PeriodListError::InvalidInterval { index: 0 })
        );
    }

    #[test]
    fn checked_intersection_matches_unchecked_for_valid_inputs() {
        let a = vec![Interval::<f64>::new(0.0_f64, 5.0)];
        let b = vec![Interval::<f64>::new(3.0_f64, 7.0)];
        assert_eq!(
            Interval::try_intersect_many(&a, &b).unwrap(),
            Interval::intersect_many(&a, &b)
        );
    }

    #[test]
    fn union_pair_overlapping() {
        let a = Interval::<f64>::new(0.0_f64, 5.0);
        let b = Interval::<f64>::new(3.0_f64, 8.0);
        let u = a.union(&b);
        assert_eq!(u.len(), 1);
        assert_eq!(u[0], Interval::<f64>::new(0.0, 8.0));
    }

    #[test]
    fn union_pair_disjoint() {
        let a = Interval::<f64>::new(0.0_f64, 3.0);
        let b = Interval::<f64>::new(5.0_f64, 8.0);
        let u = a.union(&b);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0], Interval::<f64>::new(0.0, 3.0));
        assert_eq!(u[1], Interval::<f64>::new(5.0, 8.0));
    }

    #[test]
    fn union_many_merges_two_lists() {
        let a = vec![
            Interval::<f64>::new(0.0_f64, 3.0),
            Interval::<f64>::new(7.0, 9.0),
        ];
        let b = vec![Interval::<f64>::new(2.0_f64, 5.0)];
        let u = Interval::union_many(&a, &b);
        assert_eq!(u.len(), 2);
        assert_eq!(u[0], Interval::<f64>::new(0.0, 5.0));
        assert_eq!(u[1], Interval::<f64>::new(7.0, 9.0));
    }

    #[test]
    fn display_formats_periods_via_endpoint_display() {
        let mjd = Period::<TT>::new(
            ModifiedJulianDate::<TT>::new(51_544.5).to_j2000s(),
            ModifiedJulianDate::<TT>::new(51_545.25).to_j2000s(),
        );

        assert!(mjd.to_string().contains("TT"));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_roundtrips_period_shapes() {
        let mjd = Period::<TT>::new(
            ModifiedJulianDate::<TT>::new(51_544.5).to_j2000s(),
            ModifiedJulianDate::<TT>::new(51_545.25).to_j2000s(),
        );
        let jd = Period::<TT>::new(
            JulianDate::<TT>::new(2_451_545.0).to_j2000s(),
            JulianDate::<TT>::new(2_451_546.0).to_j2000s(),
        );
        let native = Period::<TT>::new(
            Time::<TT>::from_raw_j2000_seconds(crate::qtty::Second::new(100.0)).unwrap(),
            Time::<TT>::from_raw_j2000_seconds(crate::qtty::Second::new(200.0)).unwrap(),
        );

        let mjd_json = serde_json::to_value(mjd).unwrap();
        assert_eq!(serde_json::from_value::<Period<TT>>(mjd_json).unwrap(), mjd);

        let jd_json = serde_json::to_value(jd).unwrap();
        assert_eq!(serde_json::from_value::<Period<TT>>(jd_json).unwrap(), jd);

        let native_json = serde_json::to_value(native).unwrap();
        assert_eq!(
            serde_json::from_value::<Period<TT>>(native_json).unwrap(),
            native
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_rejects_reversed_periods() {
        let err = serde_json::from_value::<Period<TT>>(json!({
            "start": 10.0,
            "end": 9.0,
        }))
        .unwrap_err();
        assert!(err.to_string().contains("start"));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_rejects_nan_scalar_time_values() {
        let res: Result<Time<TT>, serde::de::value::Error> =
            Time::<TT>::deserialize(f64::NAN.into_deserializer());
        let err = res.expect_err("nan scalar");
        assert!(
            err.to_string().contains("NaN"),
            "unexpected serde error message: {err}"
        );

        let err = serde_json::from_value::<Period<TT>>(json!({
            "start": serde_json::Value::Null,
            "end": 5.0,
        }))
        .expect_err("null start");
        assert!(
            err.to_string().contains("null"),
            "unexpected serde error message: {err}"
        );
    }
}
