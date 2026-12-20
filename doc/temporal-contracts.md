# Choosing a time representation

Start with the [scale example](../tempoch/examples/02_scales.rs). Pick the
physical coordinate first, then its external representation. These contracts
apply to the full `alloc` and default builds.

## Scale and format matrix

Every row supports `J2000s`, `JD` and `MJD`. The last column lists the only
additional scalar formats or week representations. Other combinations are
unsupported. The compiler checks the format witness at construction and use.

| Scale | Coordinate and model | Additional support |
| --- | --- | --- |
| TAI | Continuous atomic seconds | GPS seconds from 1980-01-06 00:00 UTC, or 00:00:19 TAI |
| TT | Continuous, TAI + 32.184 s by definition | — |
| TCG | Continuous geocentric coordinate, linear rate relative to TT about the 1977 IAU reference epoch | — |
| TDB | Continuous barycentric coordinate, approximate geocentric periodic TT correction | — |
| TCB | Continuous barycentric coordinate, affine rate and origin correction from TDB | — |
| ET | Experimental interoperability label using the TDB model, without SPICE kernel evaluation | — |
| UT1 | Continuous rotation coordinate, TT − ΔT from a captured context | — |
| UTC | Civil labels with steps and historical rate changes, continuous TAI-backed storage | Unix seconds since 1970-01-01 00:00 UTC |
| GPST, QZSST | Continuous nominal TAI − 19 s | Typed weeks from 1980-01-06 00:00 UTC |
| GST | Continuous nominal TAI − 19 s | Typed weeks from 1999-08-21 23:59:47 UTC |
| BDT | Continuous nominal TAI − 33 s | Typed weeks from 2006-01-01 00:00 UTC |

J2000s counts coordinate seconds relative to JD 2451545.0 on the corresponding
axis (TAI internally for UTC). Zero TT is noon on 2000-01-01 TT. JD starts at
noon on 1 January 4713 BCE in the Julian calendar. MJD subtracts 2400000.5 days.
A format change preserves the instant. A scale conversion may change its
coordinate. Reinterpreting a number on another scale can change the instant.

For elapsed SI seconds, subtract on TAI. UT1 and relativistic coordinates have
different rates. [Civil UTC](nominal-civil-utc.md) JD, MJD and Unix count nominal
86400-second days and reject an inserted leap second. Keep split coordinates
through calculations. A single f64 JD near J2000 has about 40 µs spacing.
ExactDuration checks signed nanosecond arithmetic, but conversion from a
floating quantity still rounds.

GNSS weeks carry the constellation and full week count. Seconds of week are
in [0, 604800). Resolve truncated broadcast weeks externally with an explicit
era. Broadcast clock, receiver and inter-system corrections are unsupported.
GPS is a format for TAI, distinct from the GPST scale.

## Accuracy and failure policy

* The seven-term TT/TDB model targets roughly 10 µs over 1600-01-01 through
  2200-01-01 TT. Outside that range conversions remain callable without this
  accuracy estimate. ET inherits this limitation. Topocentric corrections
  and exact agreement with a specific SPICE realization are unsupported.
* Capture one TimeContext per calculation. Record the bundle provenance,
  policy and `ctx.horizons()` alongside output. A later update affects new
  snapshots. Compiled horizon constants describe bundled data only.
* UT1 uses historical approximations before 1973 (uncertainty can reach
  hundreds of seconds in antiquity), then interpolated monthly ΔT.
  `with_builtin_eop()` prefers daily data where present and falls back
  to monthly data. Inspect the returned source and observation flags when
  predictions or fallback are unacceptable. The bundled monthly/daily
  comparison (<15 ms observed, <0.2 s predicted over the tested overlaps)
  measures model differences, not future prediction accuracy. Respect
  coverage errors. Explicit extrapolation loses those bounds.
* Civil UTC before 1961 requires explicit extrapolation. Check data freshness
  separately from representability. Successful decoding cannot predict
  unannounced leap seconds.

## Entry points and compatibility

Use `to` for infallible targets. Use `to_with`, `try_new_with`,
`try_raw_with` and `try_to_chrono_with` for a repeatable data policy.
The shorter `try_new` and `try_to` select defaults. Propagate conversion
errors at external boundaries. Convenience constructors can panic on bad
input. Use checked interval construction and half-open [start, end) bounds.

JulianDate, ModifiedJulianDate, UnixTime, GpsTime and J2000Seconds specialize
Time and document the expected input. EncodedTime is the facade compatibility
alias. Keeping these spellings avoids a source break. Use Time in new generic
interfaces. The public spelling `constats` is retained for existing imports.
None of these aliases selects another numerical implementation.

## Architecture decision 1 — one split instant, sealed targets

Accepted. Large absolute dates lose small increments in a single floating
scalar. Storing separate representations would also require synchronizing
civil interpretations after a table update. Time therefore holds a compensated
pair of seconds. The format is a type tag. Context-dependent conversion
happens at the boundary, and callers must retain their context for replay.

* tempoch-core owns the sealed scale and format witnesses, affine arithmetic
  via affn and qtty, Archive snapshots, conversion kernels and interval checks.
  A new scale needs a continuity decision, supported conversion paths,
  failure and accuracy domains, and positive and compile-fail tests.
* tempoch re-exports selected core types and forwards features. Keep policy
  and scientific algorithms in core so the facade cannot diverge.
* tempoch-ffi adapts Rust values to the [C ABI](../tempoch-ffi/README.md).
  Validate tags, ranges and pointers at that boundary, preserve errors,
  and regenerate the header when changing exported layouts or symbols.
* tempoch-validation consumes public behavior and external references.
  Keep fixtures and generators outside production dependencies. Compare
  against independent values with model-specific tolerances before widening
  support. A round trip alone can hide a shared offset error.

See the [feature table](../README.md#cargo-features) for build choices.
