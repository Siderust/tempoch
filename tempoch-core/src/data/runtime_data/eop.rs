// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

use super::utc_tai::time_data_tai_minus_utc_mjd_extrapolated;
use crate::archive::time::{EopPoint, TimeDataBundle};
use crate::earth::delta_t::delta_t_seconds_from_modern_points;
use crate::earth::eop::EopValues;
use crate::foundation::error::ConversionError;
#[cfg(not(feature = "std"))]
use crate::qtty::Real;
use crate::qtty::{Day, Quantity, Second, Unit};

pub(crate) fn time_data_delta_t(
    data: &TimeDataBundle,
    jd_ut: Day,
) -> Result<Second, ConversionError> {
    delta_t_seconds_from_modern_points(jd_ut, data.modern_delta_t_points())
}

pub(crate) fn time_data_eop_at(data: &TimeDataBundle, mjd_utc: Day) -> Option<EopValues> {
    let points = data.eop_points();
    let first = points.first()?.mjd;
    let last = points.last()?.mjd;
    let mjd_f = mjd_utc.value();
    // EOP rows mark exact sample epochs, not validity through the final day.
    if !mjd_f.is_finite() || mjd_f < first as f64 || mjd_f > last as f64 {
        return None;
    }
    let lo_i = mjd_f.floor() as i32;
    let lo = find_eop_point(points, lo_i)?;
    let frac = mjd_f - lo_i as f64;
    // At an integer MJD floor selects the sample itself. No neighbour
    // contributes, even at a quality transition or immediately before a gap.
    if frac == 0.0 {
        return Some(EopValues {
            mjd_utc,
            pm_xp: lo.pm_xp,
            pm_yp: lo.pm_yp,
            ut1_minus_utc: lo.ut1_minus_utc,
            lod: lo.lod,
            dx: lo.dx,
            dy: lo.dy,
            ut1_observed: lo.ut1_observed,
        });
    }
    let hi_i = lo_i + 1;
    let hi = find_eop_point(points, hi_i)?;
    let ut1_minus_utc = {
        // Allow extrapolation here: these calls are for internal ΔT bookkeeping
        // (correcting EOP-derived UT1-UTC to the actual UTC-TAI offset), not for
        // validating UTC representations. Pre-1961 EOP data is rare but valid.
        let lo_offset = time_data_tai_minus_utc_mjd_extrapolated(data, Day::new(lo_i as f64));
        let hi_offset = time_data_tai_minus_utc_mjd_extrapolated(data, Day::new(hi_i as f64));
        let query_offset = time_data_tai_minus_utc_mjd_extrapolated(data, mjd_utc);
        match (lo_offset, hi_offset, query_offset) {
            (Some(lo_tmu), Some(hi_tmu), Some(query_tmu)) => crate::portable::interpolate_dut1(
                (lo.ut1_minus_utc, lo_tmu),
                (hi.ut1_minus_utc, hi_tmu),
                query_tmu,
                frac,
            ),
            _ => lo.ut1_minus_utc + (hi.ut1_minus_utc - lo.ut1_minus_utc) * frac,
        }
    };

    Some(EopValues {
        mjd_utc,
        pm_xp: interpolate(lo.pm_xp, hi.pm_xp, frac),
        pm_yp: interpolate(lo.pm_yp, hi.pm_yp, frac),
        ut1_minus_utc,
        lod: interpolate(lo.lod, hi.lod, frac),
        dx: interpolate(lo.dx, hi.dx, frac),
        dy: interpolate(lo.dy, hi.dy, frac),
        ut1_observed: lo.ut1_observed && hi.ut1_observed,
    })
}

fn interpolate<U: Unit>(
    lo: Option<Quantity<U>>,
    hi: Option<Quantity<U>>,
    fraction: f64,
) -> Option<Quantity<U>> {
    let a = lo?;
    Some(a + (hi? - a) * fraction)
}

fn find_eop_point(points: &[EopPoint], mjd: i32) -> Option<EopPoint> {
    let idx = points.partition_point(|point| point.mjd < mjd);
    let point = *points.get(idx)?;
    (point.mjd == mjd).then_some(point)
}
