// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

use tempoch_core::{
    portable::{Coordinate, Dut1Policy::*, Error, Midnight, OfflineData, Policy::*},
    qtty::{Day, Second},
    TAI,
};

fn row(day: f64, offset: f64, dut1: f64, observed: bool) -> Midnight {
    Midnight {
        mjd_utc: Day::new(day),
        tai_minus_utc: Second::new(offset),
        ut1_minus_utc: Second::new(dut1),
        observed,
    }
}

#[test]
fn explicit_validity_and_leap_quality() {
    let rows = [
        row(57753., 36., -0.4, true),
        row(57754., 37., 0.6, false),
        row(57755., 37., 0.598, true),
    ];
    let data = OfflineData::new("synthetic-v1", &rows).unwrap();
    assert_eq!(data.revision(), "synthetic-v1");
    let at = |day, second, policy| data.at_utc(Day::new(day), Second::new(second), policy);
    for day in [57753., 57755.] {
        assert!(at(day, 0., ObservedOnly).unwrap().observed);
    }
    assert_eq!(at(57753., 1., ObservedOnly).unwrap_err(), Error::Predicted);
    assert_eq!(at(57754., 0., ObservedOnly).unwrap_err(), Error::Predicted);
    let leap = at(57753., 86400.25, AllowPredicted).unwrap();
    assert!(!leap.observed);
    let next = at(57754., 0., AllowPredicted).unwrap();
    assert_eq!(
        leap.tai
            .shifted_by(Second::new(0.75))
            .unwrap()
            .raw_seconds_pair(),
        next.tai.raw_seconds_pair()
    );
    let noon = at(57754., 43200., AllowPredicted).unwrap();
    let (a, b) = noon.ut1.raw_seconds_pair();
    let (c, d) = noon.tai.raw_seconds_pair();
    assert!(((a - c).value() + (b - d).value() - (0.599 - 37.)).abs() < 1e-12);
    for (day, s) in [
        (57753., 86401.),
        (57754., 86400.),
        (57754., -1.),
        (57754., f64::NAN),
        (f64::INFINITY, 0.),
        (57753.5, 0.),
    ] {
        assert_eq!(at(day, s, AllowPredicted).unwrap_err(), Error::InvalidUtc);
    }
    for (day, s) in [(57752., 0.), (57755., 0.01), (57756., 0.)] {
        assert_eq!(
            at(day, s, AllowPredicted).unwrap_err(),
            Error::OutsideCoverage
        );
    }
}

#[test]
fn reject_ambiguous_data() {
    let a = row(57753., 36., -0.4, true);
    assert!(OfflineData::new("  ", &[a]).is_err());
    assert!(OfflineData::new("x", &[]).is_err());
    for b in [
        a,
        row(57755., 36., -0.4, true),
        row(57754., 37., -0.4, true),
        row(57754., 36., 0.6, true),
        row(57754., 36.5, -0.4, true),
        row(57754., 36., f64::NAN, true),
        row(57754., f64::INFINITY, 0., true),
        row(57754., 36., -0.91, true),
        row(40000., 10., 0., true),
    ] {
        for policy in [Legacy, ContinuousUtc] {
            assert_eq!(
                OfflineData::new_with_dut1_policy("x", &[a, b], policy).unwrap_err(),
                Error::InvalidTable
            );
        }
    }
}

#[test]
fn finite_split_arithmetic() {
    assert!(Coordinate::<TAI>::new(Second::new(f64::NAN)).is_err());
    let max = Coordinate::<TAI>::new(Second::new(f64::MAX)).unwrap();
    assert!(max.shifted_by(Second::new(f64::MAX)).is_err());
    assert!(max.shifted_by(Second::new(f64::INFINITY)).is_err());
    let tai = Coordinate::<TAI>::new(Second::new(1e12))
        .unwrap()
        .shifted_by(Second::new(1e-9))
        .unwrap();
    assert_eq!(tai.raw_seconds_pair().1, Second::new(1e-9));
    let tt = tai.to_tt().unwrap();
    let back = tt.to_tai().unwrap();
    assert!((back.raw_seconds_pair().1.value() - 1e-9).abs() < 1e-14);
    #[cfg(feature = "std")]
    {
        use tempoch_core::{Time, TT};
        let (hi, lo) = tai.raw_seconds_pair();
        let host = Time::<TAI>::try_from_raw_j2000_seconds_split(hi, lo)
            .unwrap()
            .to::<TT>();
        assert_eq!(tt.raw_seconds_pair(), host.raw_seconds_pair());
    }
}

#[cfg(feature = "std")]
#[test]
fn utc_against_host_leap_history() {
    use tempoch_core::{Time, TimeContext, MJD, UTC};
    let rows = [row(57753., 36., -0.4, true), row(57754., 37., 0.6, true)];
    let data = OfflineData::new("fixture", &rows).unwrap();
    let ctx = TimeContext::new();
    for r in rows {
        let utc = Time::<UTC, MJD>::try_new_with(r.mjd_utc, &ctx).unwrap();
        let sample = data
            .at_utc(r.mjd_utc, Second::new(0.), ObservedOnly)
            .unwrap();
        assert_eq!(
            sample.tai.raw_seconds_pair(),
            utc.to::<TAI>().raw_seconds_pair()
        );
    }
}

#[test]
fn continuous_utc_accepts_dut1_crossing_the_legacy_bound() {
    // MJD 61546 and 61547 are 2027-05-21 and 2027-05-22.
    let rows = [
        row(61546., 37., 0.8999, true),
        row(61547., 37., 0.9001, true),
    ];
    assert_eq!(
        OfflineData::new("synthetic-v1", &rows).unwrap_err(),
        Error::InvalidTable
    );
    let data = OfflineData::new_with_dut1_policy("synthetic-v1", &rows, ContinuousUtc).unwrap();
    let noon = data
        .at_utc(rows[0].mjd_utc, Second::new(43200.), ObservedOnly)
        .unwrap();
    let (a, b) = noon.ut1.raw_seconds_pair();
    let (c, d) = noon.tai.raw_seconds_pair();
    assert!(((a - c).value() + (b - d).value() - (0.9 - 37.)).abs() < 1e-12);
    assert_eq!(
        data.at_utc(rows[1].mjd_utc, Second::new(1.), ObservedOnly)
            .unwrap_err(),
        Error::OutsideCoverage
    );
}

#[test]
fn continuous_utc_applies_the_new_limit_from_the_effective_midnight() {
    // MJD 61545 is 2027-05-20. Check both ends of each inclusive limit.
    for sign in [-1., 1.] {
        for (day, limit) in [(61544., 0.9), (61545., 3600.)] {
            let at_limit = [row(day, 37., sign * limit, true)];
            OfflineData::new_with_dut1_policy("fixture", &at_limit, ContinuousUtc).unwrap();
            let beyond = [row(day, 37., sign * (limit + 0.0001), true)];
            assert_eq!(
                OfflineData::new_with_dut1_policy("fixture", &beyond, ContinuousUtc).unwrap_err(),
                Error::InvalidTable
            );
        }
    }
}

#[test]
fn continuous_utc_transition_is_a_regular_midnight() {
    let rows = [row(61544., 37., 0.1, true), row(61545., 37., 0.1, true)];
    let data = OfflineData::new_with_dut1_policy("fixture", &rows, ContinuousUtc).unwrap();
    let at = |day, second| data.at_utc(Day::new(day), Second::new(second), ObservedOnly);

    assert_eq!(at(61544., 86400.).unwrap_err(), Error::InvalidUtc);
    let last = at(61544., 86399.75).unwrap();
    let midnight = at(61545., 0.).unwrap();
    assert_eq!(
        last.tai
            .shifted_by(Second::new(0.25))
            .unwrap()
            .raw_seconds_pair(),
        midnight.tai.raw_seconds_pair()
    );
}
