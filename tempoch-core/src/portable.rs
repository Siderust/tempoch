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
    /// Validate consecutive rows and nominal modern UTC bounds. The supplier
    /// remains responsible for the dates of actual leaps and data provenance.
    pub fn new(revision: &'a str, rows: &'a [Midnight]) -> Result<Self, Error> {
        if revision.trim().is_empty() || rows.is_empty() {
            return Err(Error::InvalidTable);
        }
        for (index, row) in rows.iter().enumerate() {
            day_number(row.mjd_utc).map_err(|_| Error::InvalidTable)?;
            let offset = row.tai_minus_utc.value();
            if !(10.0..=255.0).contains(&offset)
                || offset != f64::from(offset as u8)
                || !(-0.9..=0.9).contains(&row.ut1_minus_utc.value())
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
