// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Conversion context.

use crate::archive::time::TimeDataBundle;
use crate::data::runtime_data::{active_time_data, time_data_eop_at};
use crate::earth::eop::EopValues;
use crate::qtty::{Day, Second};
use alloc::sync::Arc;

/// Effective TT − UT1 model at a requested UT1 epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeltaTSource {
    Historical,
    Monthly { observed: bool },
    DailyEop { observed: bool },
}

/// Explicit, immutable context for conversions that need one.
///
/// A `TimeContext` snapshots the active time-data bundle at construction time
/// and selects which parts of that snapshot back context-required conversions.
/// The default constructor [`TimeContext::new`] uses the monthly ΔT series from
/// the captured bundle, matching the behaviour of previous versions;
/// [`TimeContext::with_builtin_eop`] selects the daily IERS `finals2000A.all`
/// series from that same snapshot for the highest-fidelity bundled UT1 path
/// inside its coverage window.
///
/// # ΔT / UT1 accuracy
///
/// | Epoch range | Default context (monthly ΔT) | `with_builtin_eop()` |
/// |---|---|---|
/// | Pre-948 CE | ±hundreds of s (Stephenson & Houlden quadratic) | same (outside EOP range) |
/// | 948–1619 | ±15 s (Stephenson & Houlden) | same |
/// | 1620–1973 | ±0.1–1 s (Meeus biennial table) | same |
/// | 1973 – EOP start | ~0.01 s (USNO monthly) | same |
/// | EOP observed range | < 15 ms from the bundled daily IERS-derived path over the compiled observed overlap | preferred highest-fidelity bundled UT1 path |
/// | EOP prediction range | < 0.2 s from the bundled short-range daily prediction over the compiled prediction overlap | preferred highest-fidelity bundled UT1 path |
/// | Beyond EOP | monthly ΔT only; prediction uncertainty grows | falls back to monthly ΔT |
///
/// The builtin EOP is only consulted inside the captured bundle's coverage;
/// outside of that range the monthly ΔT path applies unchanged. Construct a
/// fresh context after refreshing the active bundle if you want to use the
/// updated runtime data. Age never triggers a refresh or changes the model.
/// Call [Self::assert_fresh] before processing to enforce an age limit.
/// Daily mode permits monthly fallback for gaps or absent EOP. Both modes
/// accept predictions up to the snapshot horizon and use historical models
/// before the monthly series. No extrapolation past the last ΔT row.
#[derive(Debug, Clone)]
pub struct TimeContext {
    data: Arc<TimeDataBundle>,
    eop: EopSource,
    utc_pre_definition: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum EopSource {
    /// Use the monthly ΔT series only (default, bit-compatible with
    /// pre-EOP tempoch releases).
    #[default]
    None,
    /// Consult the captured daily IERS `finals2000A.all` series when the
    /// requested epoch is within coverage, and fall back to the monthly ΔT
    /// series otherwise.
    Builtin,
}

impl Default for TimeContext {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl TimeContext {
    #[inline]
    fn snapshot(eop: EopSource) -> Self {
        Self {
            data: active_time_data(),
            eop,
            utc_pre_definition: false,
        }
    }

    /// Construct a default context backed by the monthly ΔT table.
    ///
    /// This is the lightweight, always-available choice. It does not consult
    /// the daily EOP series even when the bundled data contains one.
    #[inline]
    pub fn new() -> Self {
        Self::snapshot(EopSource::None)
    }

    /// Construct a context that prefers the captured daily IERS
    /// `finals2000A.all` series for UT1 conversions when the epoch is
    /// within its coverage window.
    ///
    /// Outside the bundled EOP coverage, this falls back to the same monthly
    /// ΔT path used by [`TimeContext::new`].
    #[inline]
    pub fn with_builtin_eop() -> Self {
        Self::snapshot(EopSource::Builtin)
    }

    #[inline]
    /// Archive identity, checksums, UTC segments, monthly and daily coverage.
    pub fn time_data(&self) -> &TimeDataBundle {
        self.data.as_ref()
    }

    /// Coverage of this snapshot. Refreshing the active bundle leaves it unchanged.
    pub fn horizons(&self) -> crate::DataHorizons {
        crate::DataHorizons::from_bundle(self.time_data())
    }

    /// Allow UTC conversions for dates before 1961-01-01.
    ///
    /// By default, [`Time::<UTC>::try_from_chrono_with`](crate::Time::try_from_chrono_with) and related conversions
    /// return [`crate::ConversionError::UtcBeforeDefinition`] for any date
    /// before MJD 37 300 (1961-01-01), because UTC was not an international
    /// standard before that date and the back-extrapolated offset is
    /// historically fabricated.
    ///
    /// Calling this method on a context opts into the approximate
    /// continuation: the first official UTC-TAI segment is extrapolated
    /// backwards. Round-trips close, but the values are not
    /// standards-defined UTC.
    ///
    /// # Example
    /// ```
    /// use tempoch_core::{TimeContext, Time, UTC};
    /// use chrono::DateTime;
    ///
    /// let dt = DateTime::from_timestamp(-631_152_000, 0).unwrap();
    /// let ctx = TimeContext::new().allow_pre_definition_utc();
    /// let utc = Time::<UTC>::try_from_chrono_with(dt, &ctx).unwrap();
    /// ```
    #[inline]
    pub fn allow_pre_definition_utc(mut self) -> Self {
        self.utc_pre_definition = true;
        self
    }

    /// Whether daily EOP is preferred when available.
    #[inline]
    pub fn uses_daily_eop(&self) -> bool {
        self.eop == EopSource::Builtin
    }
    /// Check the captured Archive timestamp against a caller-supplied UTC clock.
    pub fn assert_fresh(
        &self,
        now: chrono::DateTime<chrono::Utc>,
        max_age: chrono::Duration,
    ) -> Result<(), crate::FreshnessError> {
        crate::data::status::check_age(self.data.provenance(), now, max_age)
    }
    /// Evaluate TT − UT1 in seconds at a UT1 Julian day using the conversion policy.
    pub fn delta_t_at(
        &self,
        jd_ut1: Day,
    ) -> Result<(Second, DeltaTSource), crate::ConversionError> {
        crate::model::scale::conversion::context_delta_t(jd_ut1, self)
    }

    /// Whether civil UTC can be extrapolated before 1961.
    pub fn allows_pre_definition_utc(&self) -> bool {
        self.utc_pre_definition
    }
    /// TAI − UTC at a native UTC instant, using this context's captured history.
    ///
    /// Positive leap-second labels use the offset before the midnight step.
    /// Historical UTC frequency offsets and pre-definition policy are handled
    /// by the same conversion engine as civil UTC decoding. No scalar UTC
    /// JD/MJD encoding is needed, so leap-second instants are supported.
    #[inline]
    pub fn tai_minus_utc<F: crate::TimeFormat>(
        &self,
        epoch: crate::Time<crate::UTC, F>,
    ) -> Result<Second, crate::ConversionError> {
        crate::data::runtime_data::time_data_tai_minus_utc_at(
            self.time_data(),
            epoch.raw_seconds_pair(),
            self.allows_pre_definition_utc(),
        )
    }

    /// Interpolated EOP at `mjd_utc`, if this context has an EOP source and
    /// the MJD is in range.
    ///
    /// This exposes the same interpolated values that context-backed scale
    /// conversions consult internally, so callers can inspect or reuse them
    /// without reimplementing the lookup path.
    #[inline]
    pub fn eop_at(&self, mjd_utc: Day) -> Option<EopValues> {
        match self.eop {
            EopSource::None => None,
            EopSource::Builtin => time_data_eop_at(self.time_data(), mjd_utc),
        }
    }

    /// Interpolated `UT1 - UTC` from the context's EOP source, if available.
    ///
    /// Returns `None` when this context is monthly-ΔT-only or when the epoch is
    /// outside the captured EOP coverage window.
    #[inline]
    pub fn ut1_minus_utc(&self, mjd_utc: Day) -> Option<Second> {
        self.eop_at(mjd_utc).map(|v| v.ut1_minus_utc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ConversionError, Time, UTC};

    // Other unit tests replace the active runtime bundle concurrently. These
    // regressions require the official compiled history, not a global fixture.
    fn compiled_context() -> TimeContext {
        TimeContext {
            data: crate::data::runtime_data::compiled_time_data(),
            ..TimeContext::new()
        }
    }

    #[test]
    fn utc_offsets_follow_the_captured_history_across_a_leap() {
        let ctx = compiled_context();
        for (label, offset) in [
            ("2016-12-31T23:59:59Z", 36.0),
            ("2016-12-31T23:59:60.5Z", 36.0),
            ("2017-01-01T00:00:00Z", 37.0),
        ] {
            let epoch = Time::<UTC>::try_from_chrono_with(label.parse().unwrap(), &ctx).unwrap();
            assert_eq!(ctx.tai_minus_utc(epoch).unwrap(), Second::new(offset));
        }
    }

    #[test]
    fn utc_offset_errors_follow_context_policy() {
        let ctx = compiled_context();
        let permissive = ctx.clone().allow_pre_definition_utc();
        let epoch =
            Time::<UTC>::try_from_chrono_with("1960-01-01T00:00:00Z".parse().unwrap(), &permissive)
                .unwrap();
        assert_eq!(
            ctx.tai_minus_utc(epoch),
            Err(ConversionError::UtcBeforeDefinition)
        );
        assert!(permissive.tai_minus_utc(epoch).is_ok());
        let invalid = Time::<UTC>::from_raw_j2000_seconds(Second::new(f64::INFINITY)).unwrap();
        assert_eq!(ctx.tai_minus_utc(invalid), Err(ConversionError::NonFinite));
    }
    #[test]
    fn native_civil_roundtrips_preserve_nanoseconds_at_day_and_leap_boundaries() {
        let ctx = compiled_context();
        for label in [
            "2016-12-31T23:59:59.999999999Z",
            "2016-12-31T23:59:60.000000001Z",
            "2016-12-31T23:59:60.999999999Z",
            "2017-01-01T00:00:00Z",
            "2017-01-01T23:59:59.999999999Z",
            "2017-01-02T00:00:00.000000001Z",
        ] {
            let civil: chrono::DateTime<chrono::Utc> = label.parse().unwrap();
            let epoch = Time::<UTC>::try_from_chrono_with(civil, &ctx).unwrap();
            assert_eq!(epoch.try_to_chrono_with(&ctx).unwrap(), civil, "{label}");
            let expected_offset = if civil.timestamp() < 1_483_228_800 {
                36.0
            } else {
                37.0
            };
            assert_eq!(
                ctx.tai_minus_utc(epoch).unwrap(),
                Second::new(expected_offset),
                "{label}"
            );
        }
    }
}
