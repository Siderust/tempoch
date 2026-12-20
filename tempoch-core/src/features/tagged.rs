// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Tagged serde wire formats for interchange use-cases.
//!
//! The crate-level `Serialize`/`Deserialize` impls for [`crate::Time`] and
//! [`crate::Period`] intentionally keep the scale out of band. This module
//! provides explicit scale-tagged wrappers when the payload itself must carry
//! scale identity. Both wrappers accept a format tag `F`, which is zero-cost;
//! the wire fields always carry canonical split J2000 seconds.

use crate::format::{J2000s, TimeFormat};
use crate::model::scale::{CoordinateScale, Scale};
use crate::model::time::Time;
use crate::period::Interval;
use crate::qtty::Second;
use alloc::format;
use alloc::string::String;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

const TAGGED_SCALAR_NAN_ERROR: &str = "tagged time scalars must not be NaN (±∞ is allowed at rest)";

/// Scale-tagged interchange encoding with canonical compensated J2000 seconds.
///
/// `F` is a phantom format tag and does not change the `hi`/`lo` wire fields.
#[derive(Debug, Clone, Copy)]
pub struct TaggedTime<S: Scale, F: TimeFormat = J2000s>(pub Time<S, F>);

impl<S: Scale, F: TimeFormat> PartialEq for TaggedTime<S, F> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<S: Scale, F: TimeFormat> From<Time<S, F>> for TaggedTime<S, F> {
    #[inline]
    fn from(value: Time<S, F>) -> Self {
        Self(value)
    }
}

impl<S: Scale, F: TimeFormat> From<TaggedTime<S, F>> for Time<S, F> {
    #[inline]
    fn from(value: TaggedTime<S, F>) -> Self {
        value.0
    }
}

impl<S: Scale, F: TimeFormat> Serialize for TaggedTime<S, F> {
    fn serialize<Ser>(&self, serializer: Ser) -> Result<Ser::Ok, Ser::Error>
    where
        Ser: Serializer,
    {
        let mut state = serializer.serialize_struct("TaggedTime", 3)?;
        let (hi, lo) = self.0.raw_seconds_pair();
        if !hi.is_finite() || !lo.is_finite() {
            return Err(serde::ser::Error::custom(
                "nonfinite split instant cannot be transported",
            ));
        }
        state.serialize_field("scale", S::NAME)?;
        state.serialize_field("hi", &hi.value())?;
        state.serialize_field("lo", &lo.value())?;
        state.end()
    }
}

impl<'de, S: Scale + CoordinateScale, F: crate::FormatForScale<S>> Deserialize<'de>
    for TaggedTime<S, F>
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RawTaggedTime {
            scale: String,
            hi: f64,
            lo: f64,
        }

        let raw = RawTaggedTime::deserialize(deserializer)?;
        if raw.scale != S::NAME {
            return Err(serde::de::Error::custom(format!(
                "expected scale {}, got {}",
                S::NAME,
                raw.scale
            )));
        }
        if raw.hi.is_nan() || raw.lo.is_nan() {
            return Err(serde::de::Error::custom(TAGGED_SCALAR_NAN_ERROR));
        }
        Ok(Self(
            Time::<S, J2000s>::try_from_raw_j2000_seconds_split(
                Second::new(raw.hi),
                Second::new(raw.lo),
            )
            .map_err(serde::de::Error::custom)?
            .reinterpret::<F>(),
        ))
    }
}

/// Tagged half-open interval. `F` is a phantom view; the on-wire representation
/// always holds canonical split J2000 seconds, not `F`-encoded scalars.
#[derive(Debug, Clone, Copy)]
pub struct TaggedPeriod<S: Scale, F: TimeFormat = J2000s>(pub Interval<Time<S, F>>);

impl<S: Scale, F: TimeFormat> PartialEq for TaggedPeriod<S, F> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<S: Scale, F: TimeFormat> From<Interval<Time<S, F>>> for TaggedPeriod<S, F> {
    #[inline]
    fn from(value: Interval<Time<S, F>>) -> Self {
        Self(value)
    }
}

impl<S: Scale, F: TimeFormat> From<TaggedPeriod<S, F>> for Interval<Time<S, F>> {
    #[inline]
    fn from(value: TaggedPeriod<S, F>) -> Self {
        value.0
    }
}

impl<S: Scale, F: TimeFormat> Serialize for TaggedPeriod<S, F> {
    fn serialize<Ser>(&self, serializer: Ser) -> Result<Ser::Ok, Ser::Error>
    where
        Ser: Serializer,
    {
        let mut state = serializer.serialize_struct("TaggedPeriod", 3)?;
        state.serialize_field("scale", S::NAME)?;
        state.serialize_field("start", &TaggedTime(self.0.start()))?;
        state.serialize_field("end", &TaggedTime(self.0.end()))?;
        state.end()
    }
}

impl<'de, S: Scale + CoordinateScale, F: crate::FormatForScale<S>> Deserialize<'de>
    for TaggedPeriod<S, F>
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RawTaggedTime {
            scale: String,
            hi: f64,
            lo: f64,
        }

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RawTaggedPeriod {
            scale: String,
            start: RawTaggedTime,
            end: RawTaggedTime,
        }

        let decode_time = |raw: RawTaggedTime| -> Result<Time<S, F>, D::Error> {
            if raw.scale != S::NAME {
                return Err(serde::de::Error::custom(format!(
                    "expected scale {}, got {}",
                    S::NAME,
                    raw.scale
                )));
            }
            if raw.hi.is_nan() || raw.lo.is_nan() {
                return Err(serde::de::Error::custom(TAGGED_SCALAR_NAN_ERROR));
            }
            Time::<S, J2000s>::try_from_raw_j2000_seconds_split(
                Second::new(raw.hi),
                Second::new(raw.lo),
            )
            .map(Time::reinterpret::<F>)
            .map_err(serde::de::Error::custom)
        };

        let raw = RawTaggedPeriod::deserialize(deserializer)?;
        if raw.scale != S::NAME {
            return Err(serde::de::Error::custom(format!(
                "expected scale {}, got {}",
                S::NAME,
                raw.scale
            )));
        }
        Ok(Self(
            Interval::try_new(decode_time(raw.start)?, decode_time(raw.end)?)
                .map_err(serde::de::Error::custom)?,
        ))
    }
}

/// Explicitly lossy UTC scalar interchange for civil JD, MJD and Unix.
/// The caller supplies the same immutable dataset revision on both sides
/// because compiled Archive provenance alone does not distinguish builds.
/// The scalar is encoded as IEEE-754 bits (requires lossless u64 transport).
/// The original split instant can lose precision at scalar projection.
/// Use [TaggedTime] instead for leap seconds or split precision.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UtcScalar {
    format: String,
    history_id: String,
    utc_tai_sha256: String,
    allow_pre_definition: bool,
    bits: u64,
}

impl UtcScalar {
    /// Encode with an explicit UTC history. Leap seconds have no civil scalar.
    pub fn encode_lossy<F: crate::FormatForScale<crate::UTC>>(
        time: Time<crate::UTC, F>,
        ctx: &crate::TimeContext,
        history_id: &str,
    ) -> Result<Self, crate::ConversionError> {
        if history_id.trim().is_empty() || !matches!(F::NAME, "JD" | "MJD" | "Unix") {
            return Err(crate::ConversionError::OutOfRange);
        }
        let raw = time.try_raw_with(ctx)?.value();
        if !raw.is_finite() {
            return Err(crate::ConversionError::NonFinite);
        }
        Ok(Self {
            format: F::NAME.into(),
            history_id: history_id.into(),
            utc_tai_sha256: ctx.time_data().provenance().utc_tai_sha256().into(),
            allow_pre_definition: ctx.allows_pre_definition_utc(),
            bits: raw.to_bits(),
        })
    }
    /// Require the declared format, caller revision, Archive UTC identity and policy.
    pub fn decode<F: crate::FormatForScale<crate::UTC>>(
        &self,
        ctx: &crate::TimeContext,
        history_id: &str,
    ) -> Result<Time<crate::UTC, F>, crate::ConversionError> {
        if self.format != F::NAME
            || !matches!(F::NAME, "JD" | "MJD" | "Unix")
            || history_id.trim().is_empty()
            || self.history_id != history_id
            || self.utc_tai_sha256 != ctx.time_data().provenance().utc_tai_sha256()
            || self.allow_pre_definition != ctx.allows_pre_definition_utc()
        {
            return Err(crate::ConversionError::UtcHistoryUnsupported);
        }
        let raw = f64::from_bits(self.bits);
        if !raw.is_finite() {
            return Err(crate::ConversionError::NonFinite);
        }
        Time::try_new_with(crate::qtty::Quantity::new(raw), ctx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qtty::Second;
    use crate::{Period, TT, UTC};
    use serde_json::json;

    #[test]
    fn tagged_time_roundtrips_with_scale_field() {
        let tt = Time::<TT>::from_raw_j2000_seconds(Second::new(42.5)).unwrap();
        let payload = TaggedTime(tt);
        assert_eq!(
            serde_json::to_value(payload).unwrap(),
            json!({"scale": "TT", "hi": 42.5, "lo": 0.0})
        );
        assert_eq!(
            serde_json::from_value::<TaggedTime<TT>>(json!({
                "scale": "TT",
                "hi": 42.5,
                "lo": 0.0
            }))
            .unwrap(),
            TaggedTime(tt)
        );
    }

    #[test]
    fn tagged_time_rejects_scale_mismatch() {
        let err = serde_json::from_value::<TaggedTime<UTC>>(json!({
            "scale": "TT",
            "hi": 0.0,
            "lo": 0.0
        }))
        .unwrap_err();
        assert!(err.to_string().contains("expected scale UTC"));
    }

    #[test]
    fn tagged_period_roundtrips() {
        let period = Period::<TT>::new(
            Time::<TT>::from_raw_j2000_seconds(Second::new(1.25)).unwrap(),
            Time::<TT>::from_raw_j2000_seconds(Second::new(2.5)).unwrap(),
        );
        let payload = TaggedPeriod(period);
        assert_eq!(
            serde_json::to_value(payload).unwrap(),
            json!({
                "scale": "TT",
                "start": {"scale": "TT", "hi": 1.25, "lo": 0.0},
                "end": {"scale": "TT", "hi": 2.5, "lo": 0.0}
            })
        );
        assert_eq!(
            serde_json::from_value::<TaggedPeriod<TT>>(json!({
                "scale": "TT",
                "start": {"scale": "TT", "hi": 1.25, "lo": 0.0},
                "end": {"scale": "TT", "hi": 2.5, "lo": 0.0}
            }))
            .unwrap(),
            TaggedPeriod(period)
        );
    }

    #[test]
    fn tagged_from_impls_preserve_inner_values() {
        let tt = Time::<TT>::from_raw_j2000_seconds(Second::new(3.5)).unwrap();
        let tagged_time: TaggedTime<TT> = tt.into();
        let time: Time<TT> = tagged_time.into();
        assert_eq!(time, tt);

        let period = Period::<TT>::new(
            Time::<TT>::from_raw_j2000_seconds(Second::new(1.0)).unwrap(),
            Time::<TT>::from_raw_j2000_seconds(Second::new(2.0)).unwrap(),
        );
        let tagged_period: TaggedPeriod<TT> = period.into();
        let decoded_period: Period<TT> = tagged_period.into();
        assert_eq!(decoded_period, period);
    }

    #[test]
    fn tagged_period_rejects_outer_and_nested_scale_mismatches() {
        let outer_err = serde_json::from_value::<TaggedPeriod<TT>>(json!({
            "scale": "UTC",
            "start": {"scale": "TT", "hi": 1.0, "lo": 0.0},
            "end": {"scale": "TT", "hi": 2.0, "lo": 0.0}
        }))
        .unwrap_err();
        assert!(outer_err.to_string().contains("expected scale TT"));

        let nested_err = serde_json::from_value::<TaggedPeriod<TT>>(json!({
            "scale": "TT",
            "start": {"scale": "UTC", "hi": 1.0, "lo": 0.0},
            "end": {"scale": "TT", "hi": 2.0, "lo": 0.0}
        }))
        .unwrap_err();
        assert!(nested_err.to_string().contains("expected scale TT"));
    }

    #[test]
    fn tagged_period_rejects_reversed_endpoints() {
        let err = serde_json::from_value::<TaggedPeriod<TT>>(json!({
            "scale": "TT",
            "start": {"scale": "TT", "hi": 2.0, "lo": 0.0},
            "end": {"scale": "TT", "hi": 1.0, "lo": 0.0}
        }))
        .unwrap_err();
        assert!(err
            .to_string()
            .contains("interval start must not be after end"));
    }
}

#[cfg(test)]
#[test]
fn utc_scalar_requires_captured_history() {
    use crate::archive::time::{TimeDataBundle, TimeDataProvenance};
    use crate::{TimeContext, Unix, JD, UTC};
    let ctx = TimeContext::new();
    let t = Time::<UTC>::parse_rfc3339_with("2017-01-01T00:00:00Z", &ctx)
        .unwrap()
        .reinterpret::<Unix>();
    let msg = UtcScalar::encode_lossy(t, &ctx, "v1").unwrap();
    let msg: UtcScalar = serde_json::from_slice(&serde_json::to_vec(&msg).unwrap()).unwrap();
    assert!(msg.decode::<Unix>(&ctx, "v2").is_err());
    assert!(msg.decode::<JD>(&ctx, "v1").is_err());
    assert!(msg
        .decode::<Unix>(&ctx.clone().allow_pre_definition_utc(), "v1")
        .is_err());
    let other = TimeDataBundle::new(
        vec![],
        vec![],
        0.,
        vec![],
        TimeDataProvenance::new("other", "different", "", "", ""),
    );
    crate::data::runtime_data::with_test_time_data(other, || {
        assert_eq!(msg.decode::<Unix>(&ctx, "v1").unwrap(), t);
        assert!(msg.decode::<Unix>(&TimeContext::new(), "v1").is_err());
    });
    let leap = Time::<UTC>::parse_rfc3339_with("2016-12-31T23:59:60.000000001Z", &ctx).unwrap();
    assert!(UtcScalar::encode_lossy(leap.reinterpret::<Unix>(), &ctx, "v1").is_err());
    let tagged: TaggedTime<UTC> =
        serde_json::from_slice(&serde_json::to_vec(&TaggedTime(leap)).unwrap()).unwrap();
    assert_eq!(tagged.0, leap);
}
