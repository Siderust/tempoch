// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Allocation-free, explicit time inputs for offline consumers.
use crate::qtty::{self, Day, Second};
use crate::{ContinuousScale, TAI, TT, UT1};
use affn::algebra::SplitQuantity;
use core::marker::PhantomData;

/// Defining TT minus TAI offset in SI seconds.
pub const TT_MINUS_TAI: Second = Second::new(32.184);
#[inline]
pub(crate) fn add_constant(src_hi: Second, src_lo: Second, offset: Second) -> (Second, Second) {
    SplitQuantity::<qtty::unit::Second>::new(src_hi, src_lo)
        .add_quantity(offset)
        .pair()
}

/// Failures for the bounded offline profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidTable,
    InvalidUtc,
    OutsideCoverage,
    Predicted,
    NonFinite,
}

/// Finite split J2000 coordinate on a continuous scale.
#[derive(Clone, Copy, Debug)]
pub struct Coordinate<S: ContinuousScale> {
    pair: (Second, Second),
    scale: PhantomData<S>,
}

impl<S: ContinuousScale> Coordinate<S> {
    /// Seconds since JD 2451545.0 on S.
    pub fn new(seconds: Second) -> Result<Self, Error> {
        Self::checked((seconds, Second::new(0.0)))
    }
    fn checked(pair: (Second, Second)) -> Result<Self, Error> {
        if !pair.0.value().is_finite() || !pair.1.value().is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            pair,
            scale: PhantomData,
        })
    }
    pub fn raw_seconds_pair(self) -> (Second, Second) {
        self.pair
    }

    /// Add coordinate seconds, retaining the low component.
    pub fn shifted_by(self, seconds: Second) -> Result<Self, Error> {
        if !seconds.value().is_finite() {
            return Err(Error::NonFinite);
        }
        Self::checked(add_constant(self.pair.0, self.pair.1, seconds))
    }
}

impl Coordinate<TAI> {
    pub fn to_tt(self) -> Result<Coordinate<TT>, Error> {
        Coordinate::checked(add_constant(self.pair.0, self.pair.1, TT_MINUS_TAI))
    }
}

impl Coordinate<TT> {
    pub fn to_tai(self) -> Result<Coordinate<TAI>, Error> {
        Coordinate::checked(add_constant(self.pair.0, self.pair.1, -TT_MINUS_TAI))
    }
}

/// Daily UT1 and leap history at 00:00 UTC, starting in 1972 or later.
#[derive(Clone, Copy, Debug)]
pub struct Midnight {
    pub mjd_utc: Day,
    pub tai_minus_utc: Second,
    pub ut1_minus_utc: Second,
    pub observed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Policy {
    ObservedOnly,
    AllowPredicted,
}

/// Absolute DUT1 (UT1 − UTC) limits for the supplied midnight rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dut1Policy {
    /// Require |DUT1| ≤ 0.9 SI seconds for every row.
    Legacy,
    /// Apply the [CGPM Resolution 5 (2026)] limit of 3600 SI seconds from
    /// 2027-05-20 (MJD 61545) inclusive. Earlier rows retain the 0.9 s limit.
    ///
    /// [CGPM Resolution 5 (2026)]: https://www.bipm.org/en/cgpm-2026/resolution-5
    ContinuousUtc,
}

/// The final row covers its exact midnight only.
#[derive(Clone, Copy, Debug)]
pub struct OfflineData<'a> {
    revision: &'a str,
    rows: &'a [Midnight],
}

/// Simultaneous coordinates and UT1 quality.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub tai: Coordinate<TAI>,
    pub ut1: Coordinate<UT1>,
    pub observed: bool,
}

// Interpolate UT1 − TAI to avoid smearing the leap into adjacent epochs.
pub(crate) fn interpolate_dut1(
    lo: (Second, Second),
    hi: (Second, Second),
    offset: Second,
    fraction: f64,
) -> Second {
    let a = (lo.0 - lo.1).value();
    let b = (hi.0 - hi.1).value();
    Second::new(a + fraction * (b - a)) + offset
}

fn day_number(day: Day) -> Result<i32, Error> {
    let n = day.value() as i32;
    if n < 41317 || day.value() != f64::from(n) {
        return Err(Error::InvalidUtc);
    }
    Ok(n)
}

impl<'a> OfflineData<'a> {
    /// Validate consecutive rows with the [legacy DUT1 limit](Dut1Policy::Legacy).
    ///
    /// Returns [`Error::InvalidTable`] for out-of-limit DUT1 or malformed rows.
    /// Use [`Self::new_with_dut1_policy`] to opt into the continuous UTC limit.
    pub fn new(revision: &'a str, rows: &'a [Midnight]) -> Result<Self, Error> {
        Self::new_with_dut1_policy(revision, rows, Dut1Policy::Legacy)
    }

    /// Validate consecutive rows with the selected DUT1 limit.
    ///
    /// The policy applies only to the absolute DUT1 at each supplied midnight.
    /// Day lengths and leap labels are derived from the supplied TAI − UTC
    /// offsets. The transition date alone neither inserts a leap second nor
    /// changes TAI − UTC. The supplier remains responsible for actual leap
    /// dates and data provenance.
    ///
    /// Returns [`Error::InvalidTable`] for an empty table, a blank revision,
    /// invalid or nonconsecutive midnights, or out-of-limit DUT1. TAI − UTC must
    /// be integral and in [10, 255] SI seconds, with a daily step of zero or
    /// +1 s. The daily change in UT1 − TAI must have magnitude below 0.5 s.
    /// Violations of these offset and step constraints also return
    /// [`Error::InvalidTable`].
    pub fn new_with_dut1_policy(
        revision: &'a str,
        rows: &'a [Midnight],
        dut1_policy: Dut1Policy,
    ) -> Result<Self, Error> {
        if revision.trim().is_empty() || rows.is_empty() {
            return Err(Error::InvalidTable);
        }
        for (index, row) in rows.iter().enumerate() {
            let day = day_number(row.mjd_utc).map_err(|_| Error::InvalidTable)?;
            let dut1_limit = match dut1_policy {
                Dut1Policy::ContinuousUtc if day >= 61545 => 3600.0, // 2027-05-20
                _ => 0.9,
            };
            let offset = row.tai_minus_utc.value();
            if !(10.0..=255.0).contains(&offset)
                || offset != f64::from(offset as u8)
                || !(-dut1_limit..=dut1_limit).contains(&row.ut1_minus_utc.value())
            {
                return Err(Error::InvalidTable);
            }
            if index > 0 {
                let prev = rows[index - 1];
                let step = offset - prev.tai_minus_utc.value();
                if (row.mjd_utc - prev.mjd_utc).value() != 1.0
                    || !(0.0..=1.0).contains(&step)
                    || ((row.ut1_minus_utc - prev.ut1_minus_utc).value() - step).abs() >= 0.5
                {
                    return Err(Error::InvalidTable);
                }
            }
        }
        Ok(Self { revision, rows })
    }

    pub fn revision(&self) -> &'a str {
        self.revision
    }

    /// Convert a UTC midnight MJD and elapsed SI seconds within that day.
    /// Second 86400 is accepted only on an explicit positive leap day.
    pub fn at_utc(&self, midnight: Day, elapsed: Second, policy: Policy) -> Result<Sample, Error> {
        let day = day_number(midnight)?;
        let index = usize::try_from(day - day_number(self.rows[0].mjd_utc)?)
            .map_err(|_| Error::OutsideCoverage)?;
        let lo = *self.rows.get(index).ok_or(Error::OutsideCoverage)?;
        let s = elapsed.value();
        if !(0.0..86401.0).contains(&s) {
            return Err(Error::InvalidUtc);
        }
        let (dut1, observed) = if s == 0.0 {
            (lo.ut1_minus_utc, lo.observed)
        } else {
            let hi = *self.rows.get(index + 1).ok_or(Error::OutsideCoverage)?;
            let length = 86400.0 + (hi.tai_minus_utc - lo.tai_minus_utc).value();
            if s >= length {
                return Err(Error::InvalidUtc);
            }
            (
                interpolate_dut1(
                    (lo.ut1_minus_utc, lo.tai_minus_utc),
                    (hi.ut1_minus_utc, hi.tai_minus_utc),
                    lo.tai_minus_utc,
                    s / length,
                ),
                lo.observed && hi.observed,
            )
        };
        if !observed && policy == Policy::ObservedOnly {
            return Err(Error::Predicted);
        }
        // Midnight and elapsed components remain separate until compensated addition.
        let base = Second::new((f64::from(day) - 51544.5) * 86400.0);
        Ok(Sample {
            tai: Coordinate::new(base)?
                .shifted_by(elapsed)?
                .shifted_by(lo.tai_minus_utc)?,
            ut1: Coordinate::new(base)?
                .shifted_by(elapsed)?
                .shifted_by(dut1)?,
            observed,
        })
    }
}
