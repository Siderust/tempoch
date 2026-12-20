// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Core time model: instants, scales, and conversion targets.

#[cfg(feature = "alloc")]
pub(crate) mod civil;
pub mod scale;
#[cfg(feature = "alloc")]
pub mod target;
#[cfg(feature = "alloc")]
pub mod time;

pub use scale::{ContinuousScale, CoordinateScale, Scale, TAI, TCB, TCG, TDB, TT, UT1, UTC};
#[cfg(feature = "alloc")]
pub use target::{ContextConversionTarget, ConversionTarget, InfallibleConversionTarget};
#[cfg(feature = "alloc")]
pub use time::Time;
