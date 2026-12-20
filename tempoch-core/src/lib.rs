// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

#![cfg_attr(feature = "alloc", doc = include_str!("full-api.md"))]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(
    not(feature = "alloc"),
    doc = "Core-only time arithmetic and conversions. See [`portable`] and [`ExactDuration`]."
)]
pub mod portable;
#[cfg(not(feature = "alloc"))]
pub use portable::TT_MINUS_TAI;

#[cfg(feature = "alloc")]
#[macro_use]
extern crate alloc;

#[cfg(feature = "alloc")]
pub mod data;
#[cfg(feature = "alloc")]
pub mod earth;
#[cfg(feature = "alloc")]
pub(crate) mod encoding;
#[cfg(feature = "alloc")]
pub mod features;
#[cfg(feature = "alloc")]
pub mod format;
pub mod foundation;
pub mod model;
#[cfg(feature = "alloc")]
pub mod period;
pub use affn::qtty;

#[cfg(feature = "alloc")]
pub(crate) use siderust_archive as archive;

// Compiled ΔT tables live in `siderust-archive`; these are crate-local shims.
#[cfg(feature = "alloc")]
use crate::archive::time::bundled::snapshot;
#[cfg(feature = "alloc")]
use crate::qtty::Day;

#[allow(unused_imports)]
#[cfg(feature = "alloc")]
pub(crate) use snapshot as time_data;
#[cfg(feature = "alloc")]
pub(crate) const MODERN_DELTA_T_START_MJD: Day = Day::new(snapshot::MODERN_DELTA_T_START_MJD);
#[cfg(feature = "alloc")]
pub(crate) const MODERN_DELTA_T_END_MJD: Day = Day::new(snapshot::MODERN_DELTA_T_END_MJD);

#[cfg(feature = "alloc")]
pub use earth::eop;
#[cfg(feature = "alloc")]
pub use foundation::{constats, error};

#[cfg(feature = "runtime-data-fetch")]
pub use data::runtime_data::{
    fetch_latest_time_data, refresh_runtime_time_data, update_runtime_time_data,
};
#[cfg(feature = "alloc")]
pub use data::status::{
    assert_fresh as assert_time_data_fresh, time_data_status, ActiveTimeDataSource, DataHorizons,
    FreshnessError, TimeDataStatus,
};
#[cfg(feature = "alloc")]
pub use earth::context::{DeltaTSource, TimeContext};
#[cfg(feature = "alloc")]
pub use earth::delta_t::{
    delta_t_seconds, delta_t_seconds_extrapolated, DELTA_T_PREDICTION_HORIZON_MJD,
};
#[cfg(feature = "alloc")]
pub use earth::eop::{eop_end, eop_observed_end, eop_start};
#[cfg(feature = "alloc")]
pub use features::TimeInstant;
#[cfg(feature = "alloc")]
pub use format::{
    FormatForScale, FormatOptions, FormatPrecision, GnssWeek, GnssWeekScale, GpsTime,
    InfallibleFormatForScale, J2000Seconds, J2000s, JulianDate, ModifiedJulianDate, TimeFormat,
    Unix, UnixTime, GPS, JD, MJD,
};
#[cfg(feature = "alloc")]
pub use foundation::constats::{
    gps_epoch_jd_tai, gps_epoch_jd_utc, gps_epoch_tai, iau_time_epoch_t0_jd, j2000_jd_tt,
    tdb_tt_model_high_accuracy_end_jd, tdb_tt_model_high_accuracy_start_jd, unix_epoch_jd,
    unix_epoch_mjd, utc_defined_from_mjd, GPS_EPOCH_JD_UTC_DAY, GPS_EPOCH_TAI_MINUS_UTC,
    IAU_TIME_EPOCH_T0_JD_DAY, J2000_JD_TT_DAY, TDB_TT_MODEL_HIGH_ACCURACY_END_JD_DAY,
    TDB_TT_MODEL_HIGH_ACCURACY_START_JD_DAY, TT_MINUS_TAI, UNIX_EPOCH_JD_DAY,
    UTC_DEFINED_FROM_MJD_DAY,
};
pub use foundation::duration::{DurationError, ExactDuration, NANOS_PER_SECOND};
pub use foundation::error::ConversionError;
#[cfg(feature = "std")]
pub use foundation::error::TimeDataError;
pub use model::scale::{
    ContinuousScale, CoordinateScale, Scale, BDT, ET, GPST, GST, QZSST, TAI, TCB, TCG, TDB, TT,
    UT1, UTC,
};
#[cfg(feature = "alloc")]
pub use model::target::{ContextConversionTarget, ConversionTarget, InfallibleConversionTarget};
#[cfg(feature = "alloc")]
pub use model::time::Time;
#[cfg(feature = "alloc")]
pub use period::{
    complement_within, series::TimeSeries, series::TimeSeriesError, Interval, InvalidIntervalError,
    Period, PeriodListError,
};
#[cfg(feature = "alloc")]
pub const MODERN_DELTA_T_OBSERVED_END_MJD: Day =
    Day::new(snapshot::MODERN_DELTA_T_OBSERVED_END_MJD);

#[cfg(feature = "serde")]
pub use features::tagged;

#[cfg(test)]
#[cfg(feature = "alloc")]
mod size_tests {
    use super::*;
    #[test]
    fn time_uses_compensated_pair_storage() {
        assert_eq!(core::mem::size_of::<Time<TT>>(), 16);
        assert_eq!(core::mem::size_of::<Time<TAI>>(), 16);
        assert_eq!(core::mem::size_of::<Time<TDB>>(), 16);
        assert_eq!(core::mem::size_of::<Time<TCG>>(), 16);
        assert_eq!(core::mem::size_of::<Time<TCB>>(), 16);
        assert_eq!(core::mem::size_of::<Time<UT1>>(), 16);
        assert_eq!(core::mem::size_of::<Time<UTC>>(), 16);
    }
}
