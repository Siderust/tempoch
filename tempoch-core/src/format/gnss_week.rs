// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! GNSS week-number and seconds-of-week formatting for `Time<S>` on the
//! supported continuous GNSS scales (`GPST`, `GST`, `BDT`, `QZSST`).
//!
//! Each constellation has its own epoch:
//!
//! | System | Scale  | Epoch (UTC)            | Week-number rollover |
//! |--------|--------|------------------------|----------------------|
//! | GPS    | `GPST` | 1980-01-06T00:00:00Z   | 1024 weeks           |
//! | Galileo| `GST`  | 1999-08-21T23:59:47Z   | 4096 weeks           |
//! | BeiDou | `BDT`  | 2006-01-01T00:00:00Z   | 8192 weeks           |
//! | QZSS   | `QZSST`| Same as GPS            | 1024 weeks (legacy)  |
//!
//! UTC labels identify physical origins. Week boundaries occur at midnight
//! in continuous system time. In particular GST was 13 s ahead of UTC
//! at its origin (Galileo OS SIS ICD §5.1.2).
//!
//! Input components have integral nanosecond resolution. Decomposition
//! rounds the split subsecond residual to nearest ns, ties away from
//! zero on that signed residual. All u32 full weeks fit within 2^53
//! whole seconds. A rounded carry beyond the last week is an error.
//!
//! See:
//! * IS-GPS-200 §20.3.3.3.1.1 (GPS week)
//! * Galileo OS-SIS-ICD §5.1.2 (GST)
//! * BeiDou ICD-OS §3.4 (BDT)
//! * IS-QZSS-PNT (QZSS week, GPS-compatible)

use crate::foundation::error::ConversionError;
use crate::model::scale::{CoordinateScale, BDT, GPST, GST, QZSST};
use crate::model::time::Time;
#[cfg(not(feature = "std"))]
use crate::qtty::Real;

const SECONDS_PER_WEEK: crate::qtty::i128::Second = crate::qtty::i128::Second::new(7 * 86_400);

/// Full, zero-based week and time of week on a single GNSS scale.
/// Truncated broadcast fields are unsupported. Resolve the era against
/// an explicit reference before calling [Self::new].
///
/// ```compile_fail
/// use tempoch_core::{GPST,GST,Time};
/// let gps=Time::<GPST>::new(0.).to_gnss_week().unwrap();
/// let _=Time::<GST>::from_gnss_week(gps);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GnssWeek<S: GnssWeekScale> {
    scale: core::marker::PhantomData<S>,
    /// Full week number since the constellation's defined epoch (no rollover).
    week: crate::qtty::u32::Week,
    /// Seconds since the start of `week` in `[0, 604800)`.
    seconds_of_week: crate::qtty::u32::Second,
    /// Subsecond nanoseconds remainder in `[0, 1_000_000_000)`.
    subsecond_nanos: crate::qtty::u32::Nanosecond,
}

impl<S: GnssWeekScale> GnssWeek<S> {
    /// Full week since the epoch of S.
    pub fn week(&self) -> crate::qtty::u32::Week {
        self.week
    }

    /// Construct, validating ranges.
    pub fn new(
        week: crate::qtty::u32::Week,
        seconds_of_week: crate::qtty::u32::Second,
        subsecond_nanos: crate::qtty::u32::Nanosecond,
    ) -> Result<Self, ConversionError> {
        if seconds_of_week.value() as i128 >= SECONDS_PER_WEEK.value()
            || subsecond_nanos.value() >= 1_000_000_000
        {
            return Err(ConversionError::OutOfRange);
        }
        Ok(Self {
            scale: core::marker::PhantomData,
            week,
            seconds_of_week,
            subsecond_nanos,
        })
    }

    /// Return the subsecond nanoseconds remainder as a typed unsigned integer quantity.
    ///
    /// The returned value is always in `[0, 1_000_000_000)` nanoseconds.
    pub fn subsecond_nanoseconds_u(&self) -> crate::qtty::u32::Nanosecond {
        self.subsecond_nanos
    }

    /// Return the seconds since the start of the week as a typed unsigned integer quantity.
    ///
    /// The returned value is always in `[0, 604_800)` seconds.
    pub fn seconds_of_week_u(&self) -> crate::qtty::u32::Second {
        self.seconds_of_week
    }

    /// Construct from a typed unsigned nanosecond quantity.
    ///
    /// Rejects values ≥ 1 × 10⁹ ns.
    pub fn new_with_nanoseconds_u(
        week: crate::qtty::u32::Week,
        seconds_of_week: crate::qtty::u32::Second,
        subsecond: crate::qtty::u32::Nanosecond,
    ) -> Result<Self, ConversionError> {
        Self::new(week, seconds_of_week, subsecond)
    }

    /// Convert back to a total ExactDuration since the scale's epoch.
    pub fn to_duration_since_epoch(&self) -> crate::ExactDuration {
        let week_count = self.week.value() as i128;
        let sow = self.seconds_of_week.value() as i128;
        let seconds = week_count * SECONDS_PER_WEEK.value() + sow;
        let nanos = seconds * 1_000_000_000 + self.subsecond_nanos.value() as i128;
        crate::ExactDuration::from_nanos(nanos)
    }
}

/// Sealed trait providing the J2000-second offset of each GNSS scale's epoch.
///
/// Implemented for `GPST`, `GST`, `BDT`, `QZSST` only.
pub trait GnssWeekScale: CoordinateScale {
    /// Nominal start-of-week-zero in *system time* J2000 seconds (computed
    /// from the constellation's epoch expressed as TAI minus the fixed
    /// system-time offset).
    fn epoch_j2000_seconds() -> f64;

    /// Maximum representable week number before rollover, for documentation
    /// and validation purposes (the conversion itself uses full weeks).
    fn rollover_period_weeks() -> u32;
}

// Empirically anchored constants: each value is the J2000-coordinate-seconds
// of the constellation's defined week-0/second-0 epoch, where week 0 starts
// at the listed UTC instant converted to the GNSS scale's continuous
// coordinate axis. These are *definitions* tied to the system's published
// week-numbering scheme, not derived from a calendar formula.
//
// To regenerate: convert the published epoch from UTC into the target GNSS
// scale via `Time::<S>::from(parse_rfc3339_utc(epoch)).to_j2000s()` and read
// the total J2000 seconds.
const GPST_EPOCH_J2000_SECONDS: f64 = -630_763_200.0;
const GST_EPOCH_J2000_SECONDS: f64 = -11_448_000.0;
const BDT_EPOCH_J2000_SECONDS: f64 = 189_345_600.0;
const QZSST_EPOCH_J2000_SECONDS: f64 = GPST_EPOCH_J2000_SECONDS;

impl GnssWeekScale for GPST {
    fn epoch_j2000_seconds() -> f64 {
        GPST_EPOCH_J2000_SECONDS
    }
    fn rollover_period_weeks() -> u32 {
        1024
    }
}
impl GnssWeekScale for GST {
    fn epoch_j2000_seconds() -> f64 {
        GST_EPOCH_J2000_SECONDS
    }
    fn rollover_period_weeks() -> u32 {
        4096
    }
}
impl GnssWeekScale for BDT {
    fn epoch_j2000_seconds() -> f64 {
        BDT_EPOCH_J2000_SECONDS
    }
    fn rollover_period_weeks() -> u32 {
        8192
    }
}
impl GnssWeekScale for QZSST {
    fn epoch_j2000_seconds() -> f64 {
        QZSST_EPOCH_J2000_SECONDS
    }
    fn rollover_period_weeks() -> u32 {
        1024
    }
}

impl<S: GnssWeekScale> Time<S> {
    /// Decompose this GNSS-scale instant into `(week, seconds_of_week,
    /// subsecond_nanos)` since the constellation's defined epoch.
    ///
    /// The week number is *full* (no rollover applied); callers wanting the
    /// modular broadcast value should compute
    /// `week % S::rollover_period_weeks()`.
    ///
    /// The whole-second decomposition uses integer arithmetic on the split-f64
    /// storage pair. The `subsecond_nanos` field is computed from the
    /// fractional remainder; see the module doc for precision limits.
    pub fn to_gnss_week(&self) -> Result<GnssWeek<S>, ConversionError> {
        let (hi, lo) = self.to_j2000s().raw_seconds_pair();
        let hi_val = hi.value();
        let lo_val = lo.value();

        if !hi_val.is_finite() || !lo_val.is_finite() {
            return Err(ConversionError::NonFinite);
        }
        let epoch = S::epoch_j2000_seconds();
        if hi_val < epoch
            || (hi_val == epoch && lo_val < 0.)
            || hi_val > epoch + (u32::MAX as f64 + 1.) * SECONDS_PER_WEEK.value() as f64
        {
            return Err(ConversionError::OutOfRange);
        }
        // Round hi to the nearest integer second so the residual stays small.
        let hi_int = hi_val.round();
        // sub_sec is the fractional-second part: the error of rounding hi, plus lo.
        let sub_sec = (hi_val - hi_int) + lo_val;

        // All epoch constants are exact integers expressible in f64 and i128.
        let epoch_i128 = S::epoch_j2000_seconds() as i128;
        // hi_int is within J2000-seconds range; cast via i64 then i128 is safe.
        let hi_i128 = hi_int as i64 as i128;
        let mut secs_since_epoch = hi_i128 - epoch_i128;

        // Convert sub-second residual to nanoseconds, handling carry.
        let raw_nanos = (sub_sec * 1.0e9).round() as i64;
        let sub_nanos = if raw_nanos < 0 {
            secs_since_epoch -= 1;
            (raw_nanos + 1_000_000_000) as u32
        } else if raw_nanos >= 1_000_000_000 {
            secs_since_epoch += 1;
            (raw_nanos - 1_000_000_000) as u32
        } else {
            raw_nanos as u32
        };

        if secs_since_epoch < 0 {
            return Err(ConversionError::OutOfRange);
        }

        let total_secs = secs_since_epoch as u64;
        let week_u64 = total_secs / SECONDS_PER_WEEK.value() as u64;
        if week_u64 > u32::MAX as u64 {
            return Err(ConversionError::OutOfRange);
        }
        let week = week_u64 as u32;
        let seconds_of_week = (total_secs % SECONDS_PER_WEEK.value() as u64) as u32;

        GnssWeek::new(
            crate::qtty::u32::Week::new(week),
            crate::qtty::u32::Second::new(seconds_of_week),
            crate::qtty::u32::Nanosecond::new(sub_nanos),
        )
    }

    /// Build a GNSS-scale instant from `(week, seconds_of_week,
    /// subsecond_nanos)` since the constellation's defined epoch.
    ///
    /// Uses `try_add_exact` to add the integer whole-second and nanosecond
    /// components to the epoch separately, preserving sub-millisecond
    /// precision within the split-f64 storage limits.
    pub fn from_gnss_week(gw: GnssWeek<S>) -> Result<Self, ConversionError> {
        let epoch =
            Time::<S>::from_raw_j2000_seconds(crate::qtty::Second::new(S::epoch_j2000_seconds()))?;
        epoch
            .try_add_exact(gw.to_duration_since_epoch())
            .map_err(|_| ConversionError::OutOfRange)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::iso::parse_rfc3339_utc;

    #[test]
    fn gps_epoch_is_week_zero_second_zero() {
        let utc = parse_rfc3339_utc("1980-01-06T00:00:00Z").unwrap();
        let gpst: Time<GPST> = utc.to::<GPST>();
        let gw = gpst.to_gnss_week().unwrap();
        assert_eq!(gw.week.value(), 0, "expected week 0, got {gw:?}");
        assert_eq!(gw.seconds_of_week.value(), 0, "expected sow=0, got {gw:?}");
        assert_eq!(gw.subsecond_nanos.value(), 0, "expected ns=0, got {gw:?}");
    }

    #[test]
    fn galileo_epoch_is_week_zero_second_zero() {
        let utc = parse_rfc3339_utc("1999-08-21T23:59:47Z").unwrap();
        let gst: Time<GST> = utc.to::<GST>();
        let gw = gst.to_gnss_week().unwrap();
        assert_eq!(gw.week.value(), 0, "expected GST week 0, got {gw:?}");
        assert_eq!(gw.seconds_of_week.value(), 0, "expected sow=0, got {gw:?}");
        assert_eq!(gw.subsecond_nanos.value(), 0, "expected ns=0, got {gw:?}");
    }

    #[test]
    fn beidou_epoch_is_week_zero_second_zero() {
        let utc = parse_rfc3339_utc("2006-01-01T00:00:00Z").unwrap();
        let bdt: Time<BDT> = utc.to::<BDT>();
        let gw = bdt.to_gnss_week().unwrap();
        assert_eq!(gw.week.value(), 0, "expected BDT week 0, got {gw:?}");
        assert_eq!(gw.seconds_of_week.value(), 0, "expected sow=0, got {gw:?}");
        assert_eq!(gw.subsecond_nanos.value(), 0, "expected ns=0, got {gw:?}");
    }

    #[test]
    fn qzsst_aligned_with_gpst() {
        let utc = parse_rfc3339_utc("1980-01-06T00:00:00Z").unwrap();
        let q: Time<QZSST> = utc.to::<QZSST>();
        let gp: Time<GPST> = utc.to::<GPST>();
        let qw = q.to_gnss_week().unwrap();
        let gw = gp.to_gnss_week().unwrap();
        assert_eq!(qw.week, gw.week);
        assert_eq!(qw.seconds_of_week, gw.seconds_of_week);
        assert_eq!(qw.subsecond_nanos, gw.subsecond_nanos);
    }

    /// Round-trip test at GPS week 2200, sow 345600, subsecond 123_456_789 ns.
    /// The integer-arithmetic path must preserve all three fields exactly
    /// within the split-f64 storage tolerance.
    #[test]
    fn gps_week_round_trip_nanosecond_accurate() {
        let gw = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(2200),
            crate::qtty::u32::Second::new(345_600),
            crate::qtty::u32::Nanosecond::new(123_456_789),
        )
        .unwrap();
        let t = Time::<GPST>::from_gnss_week(gw).unwrap();
        let back = t.to_gnss_week().unwrap();
        assert_eq!(back.week, gw.week, "week mismatch: {back:?} vs {gw:?}");
        assert_eq!(
            back.seconds_of_week, gw.seconds_of_week,
            "sow mismatch: {back:?} vs {gw:?}"
        );
        assert_eq!(back.subsecond_nanos, gw.subsecond_nanos);
    }

    /// Week boundary: sow = 604_799, subsecond = 999_999_999 ns.
    #[test]
    fn gps_week_boundary() {
        let gw = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(2200),
            crate::qtty::u32::Second::new(604_799),
            crate::qtty::u32::Nanosecond::new(999_999_999),
        )
        .unwrap();
        let t = Time::<GPST>::from_gnss_week(gw).unwrap();
        let back = t.to_gnss_week().unwrap();
        assert_eq!(back.week, gw.week, "week mismatch at boundary: {back:?}");
        assert_eq!(
            back.seconds_of_week, gw.seconds_of_week,
            "sow mismatch at boundary: {back:?}"
        );
        assert_eq!(back.subsecond_nanos, gw.subsecond_nanos);
    }

    /// GPS week 1024 rollover: the full week number must not wrap.
    #[test]
    fn gps_week_1024_no_rollover() {
        let gw = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(1024),
            crate::qtty::u32::Second::new(0),
            crate::qtty::u32::Nanosecond::new(0),
        )
        .unwrap();
        let t = Time::<GPST>::from_gnss_week(gw).unwrap();
        let back = t.to_gnss_week().unwrap();
        assert_eq!(back.week.value(), 1024);
        assert_eq!(back.seconds_of_week.value(), 0);
        assert_eq!(back.subsecond_nanos.value(), 0);
    }

    /// GPS week 2048 (second rollover boundary).
    #[test]
    fn gps_week_2048_no_rollover() {
        let gw = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(2048),
            crate::qtty::u32::Second::new(0),
            crate::qtty::u32::Nanosecond::new(0),
        )
        .unwrap();
        let t = Time::<GPST>::from_gnss_week(gw).unwrap();
        let back = t.to_gnss_week().unwrap();
        assert_eq!(back.week.value(), 2048);
        assert_eq!(back.seconds_of_week.value(), 0);
        assert_eq!(back.subsecond_nanos.value(), 0);
    }

    #[test]
    fn rollover_periods_are_documented() {
        assert_eq!(<GPST as GnssWeekScale>::rollover_period_weeks(), 1024);
        assert_eq!(<GST as GnssWeekScale>::rollover_period_weeks(), 4096);
        assert_eq!(<BDT as GnssWeekScale>::rollover_period_weeks(), 8192);
        assert_eq!(<QZSST as GnssWeekScale>::rollover_period_weeks(), 1024);
    }

    #[test]
    fn out_of_range_inputs_rejected() {
        assert!(GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(0),
            crate::qtty::u32::Second::new(604_800),
            crate::qtty::u32::Nanosecond::new(0),
        )
        .is_err());
        assert!(GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(0),
            crate::qtty::u32::Second::new(0),
            crate::qtty::u32::Nanosecond::new(1_000_000_000),
        )
        .is_err());
    }

    #[test]
    fn subsecond_nanoseconds_u_matches_field() {
        let gw = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(100),
            crate::qtty::u32::Second::new(12_345),
            crate::qtty::u32::Nanosecond::new(987_654_321),
        )
        .unwrap();
        assert_eq!(gw.subsecond_nanoseconds_u().value(), 987_654_321_u32);
    }

    #[test]
    fn new_with_nanoseconds_u_accepts_valid() {
        let ns = crate::qtty::u32::Nanosecond::new(123_456_789);
        let gw = GnssWeek::<GPST>::new_with_nanoseconds_u(
            crate::qtty::u32::Week::new(500),
            crate::qtty::u32::Second::new(100_000),
            ns,
        )
        .unwrap();
        assert_eq!(gw.subsecond_nanos.value(), 123_456_789);
    }

    #[test]
    fn new_with_nanoseconds_u_rejects_invalid() {
        // out of range
        let big = crate::qtty::u32::Nanosecond::new(1_000_000_000);
        assert!(GnssWeek::<GPST>::new_with_nanoseconds_u(
            crate::qtty::u32::Week::new(0),
            crate::qtty::u32::Second::new(0),
            big,
        )
        .is_err());
    }

    #[test]
    fn to_gnss_week_overflow_returns_out_of_range() {
        let last = GnssWeek::<GPST>::new(
            crate::qtty::u32::Week::new(u32::MAX),
            crate::qtty::u32::Second::new(604799),
            crate::qtty::u32::Nanosecond::new(999999999),
        )
        .unwrap();
        let time = Time::<GPST>::from_gnss_week(last).unwrap();
        assert_eq!(time.to_gnss_week(), Ok(last));
        assert_eq!(
            time.add_exact(crate::ExactDuration::NANOSECOND)
                .to_gnss_week(),
            Err(ConversionError::OutOfRange)
        );
    }

    #[test]
    fn pre_epoch_and_nonfinite() {
        let epoch = Time::<GST>::new(GST_EPOCH_J2000_SECONDS);
        assert_eq!(
            epoch
                .sub_exact(crate::ExactDuration::NANOSECOND)
                .to_gnss_week(),
            Err(ConversionError::OutOfRange)
        );
        assert_eq!(
            Time::<GST>::new(f64::INFINITY).to_gnss_week(),
            Err(ConversionError::NonFinite)
        );
    }
}
