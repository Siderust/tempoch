Typed astronomical time primitives.

The central type is [`Time<S, F>`] (default `F` = [`J2000s`]), where `S` is a [`Scale`]
marker (`TT`, `TAI`, `UTC`, `UT1`, `TDB`, `TCG`, `TCB`) and `F` is a [`TimeFormat`]
tag (`JD`, `MJD`, [`J2000s`], [`Unix`], [`GPS`]).

`tempoch` makes a few explicit modeling decisions:

- [`Time<S, F>`] is an instant on a scale-specific axis; `F` only types external
  views (`raw()`, conversion targets), not a second storage layout.
- [`Period<S, F>`](Period) aliases [`Interval<Time<S, F>>`](Interval), while
  [`TimeSeries<S, F>`](TimeSeries) iterates such instants. All default to `J2000s`.
- Time arithmetic follows affine rules: instant minus instant yields a
  duration; shifting an instant by a duration yields another instant.
- Internal storage is always a compensated `(hi, lo)` pair of J2000-based seconds
  so large epoch values can retain small corrections and sub-second detail.
- `JD`, `MJD`, `J2000s`, `Unix`, and `GPS` are conversion targets, not alternate
  stored encodings.
- `UTC` keeps special civil semantics: it is stored as a continuous instant
  and interpreted through the active UTC-TAI table when civil labels are
  needed.

- Use [`Time::try_new_with`] to check scalar inputs against a captured
  context. [`Time::try_new`] uses a fresh snapshot. [`Time::new`] requires
  [`InfallibleFormatForScale`] and can panic on invalid input.
- `UTC`: civil (`chrono`) and POSIX ([`Unix`]); `TAI`: GPS ([`GPS`])
- Unified targets: [`Time::to`], [`Time::try_to`], [`Time::to_with`] and
  their period-level equivalents. Prefer
  [`try_to`](Time::try_to) or [`to_with`](Time::to_with) for [`Unix`] so positive
  leap-second instants are rejected when they are not representable as POSIX.
- [`Time::to_j2000s`], [`Time::reinterpret`], and aliases
  such as [`crate::JulianDate`].
- [`JulianDate`], [`ModifiedJulianDate`], [`UnixTime`], and [`GpsTime`] implement [`Into`] into default-tagged
  [`Time<S>`] / [`Time<UTC>`] / [`Time<TAI>`], so APIs such as [`Period::try_new`](crate::Period) accept encoded
  endpoints without spelling [`Time::to_j2000s`]. [`J2000Seconds<S>`] is already [`Time<S>`]; no conversion needed.

See [`constats`] for epoch [`Time`] helpers, day/second scratch constants, and offsets.

# Module map

- [`foundation`]: shared sealed traits, typed constants, and error types.
- [`model`]: [`Time`], scale markers, and conversion targets.
- `format`: external format markers and format conversion traits.
- `encoding`: crate-local JD/MJD/J2000/Unix arithmetic helpers.
- [`earth`]: ΔT, EOP, and [`TimeContext`] Earth-rotation policy.
- [`data`]: runtime access to bundled and optionally refreshed time-data tables.
- [`period`]: interval and period-list algebra.
- [`features`]: optional serde/tagged/time-instant integration helpers.

Reference modules:

- [`earth::delta_t`]: piecewise ΔT (`TT - UT1`) model and modern tabular segment.
- [`earth::eop`]: public EOP sampling API over bundled IERS series.
- [`earth::context`]: immutable time-data snapshot plus conversion policy.

## `no_std` support

`tempoch-core` is written against `core` / `alloc`. Feature flags:

- **`std`** (default): full API, including runtime table swap and
  `std::error::Error`. Implies `alloc`. Forwards `siderust-archive/std`.
- **`alloc`**: heap-backed period lists, shared time-data handles, and
  bundled time data.
- **`serde`** enables serialization and implies `alloc`.
- **`runtime-data-fetch`** enables host updates and implies `std`.
