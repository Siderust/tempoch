# tempoch

**Astronomical time for Rust, with time scales and units checked at compile time.**

[![Crates.io](https://img.shields.io/crates/v/tempoch.svg)](https://crates.io/crates/tempoch)
[![API documentation](https://docs.rs/tempoch/badge.svg)](https://docs.rs/tempoch)
[![CI](https://github.com/Siderust/tempoch/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/Siderust/tempoch/actions/workflows/ci.yml)

Convert an observation timestamp to Terrestrial Time, express an ephemeris epoch
as a Julian date, or sample a time range at a fixed cadence. `tempoch` makes the
time scale explicit in each type and uses compensated J2000 seconds internally
to preserve small corrections when working with large epochs.

## Quick start

```sh
cargo add tempoch
```

Convert the Unix epoch from UTC to TT and print its Modified Julian Date.

```rust
use tempoch::qtty::Second;
use tempoch::{Time, UnixTime, MJD, TT, UTC};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let utc: Time<UTC> = UnixTime::try_new(Second::new(0.0))?.into();
    let tt: Time<TT> = utc.to::<TT>();

    println!("TT MJD: {:.9}", tt.to::<MJD>());
    Ok(())
}
```

### Rust quantity compatibility

Import units and quantities from `tempoch::qtty` to match this crate's public
types. [affn 0.13](https://docs.rs/affn/0.13.0/affn/) and
[Archive 0.3](https://docs.rs/siderust-archive/0.3.1/siderust_archive/)
share `qtty` 0.10.1 with `qtty-ffi`. UTC and Earth orientation data can be used directly.
Align direct `qtty` dependencies to 0.10.1 when exchanging quantities with
`tempoch`. Dividing two quantities of the same unit
now returns a dimensionless ratio. Call `.value()` on that ratio when an
external interface requires a scalar.

## What you can do

| Task | API |
| --- | --- |
| Convert between astronomical and civil time scales | Use `Time<S, F>` and `.to::<TT>()`, `.to::<UTC>()`, or `.to::<TDB>()`. Available scales include TT, TAI, UTC, UT1, TDB, TCG, TCB, ET, GPST, GST, BDT and QZSST. |
| Convert with Earth-orientation data | Use `.to_with::<UT1>(&ctx)` to keep the data snapshot explicit and reuse it across conversions. |
| Read or write epoch coordinates | Use `JD`, `MJD`, and `J2000s` for coordinates, or `Unix` and `GPS` for transport formats. |
| Compute a duration or shift an instant | Subtract two instants to get a duration. Add or subtract a duration to shift an instant. |
| Work with observation windows | Use half-open `Period<S, F>` values for intersections and gaps, and `TimeSeries<S, F>` for evenly spaced samples. |

The scale comes first in `Time<S, F>`. For example, `Time<TT, JD>` expresses an
instant as Julian Date on the TT scale. Changing the format keeps the
compensated internal representation.

## UTC, UT1, and time data

UTC conversions account for leap seconds using the active UTC–TAI tables.
Dates before 1961 require explicit opt-in to approximate extrapolation. UTC
Julian dates use nominal 86,400-second civil days, so encoding a leap-second
instant as UTC JD or MJD returns an error. See the [civil UTC guide](doc/nominal-civil-utc.md)
for calendar offsets and elapsed durations.

The default `TimeContext` uses monthly ΔT for UT1. Use
`TimeContext::with_builtin_eop()` to prefer daily IERS Earth-orientation
parameters where available, with monthly ΔT as the fallback. Inspect the active
bundle with `time_data_status()` and the captured horizons with `ctx.horizons()`. Daily EOP requires a snapshot containing those rows. The
UTC–TAI, ΔT, and EOP datasets come from [Siderust Archive](https://github.com/Siderust/archive).

## Cargo features

| Feature | Use |
| --- | --- |
| No default features | [Offline conversions](doc/portable.md) with caller-supplied UTC and UT1 data, split coordinates and checked durations. |
| `std` (default) | Standard library integration, including `chrono` clock support. |
| `alloc` | Heap-backed APIs on `no_std` targets. Set `default-features = false`. |
| `serde` | Serialize typed times and periods. Use `tagged::TaggedTime` or `tagged::TaggedPeriod` to carry the scale name and both components of the split seconds. |
| `runtime-data-fetch` | Enable fetching and caching updated time data at runtime. Requires `std`. |

## Examples and documentation

- [Scale and format contracts, model limits and architecture](doc/temporal-contracts.md)
- [API reference](https://docs.rs/tempoch)
- [Scale conversions](tempoch/examples/02_scales.rs), [time formats](tempoch/examples/03_formats.rs), and [period operations](tempoch/examples/04_periods.rs)
- [Serde](tempoch/examples/05_serde.rs) and [time data](tempoch/examples/06_runtime_tables.rs)
- [Allocation-free time example](tempoch/examples/08_offline.rs) and [target checks](scripts/check-portable.sh)
- [C API](tempoch-ffi/README.md) and [contributing guide](CONTRIBUTING.md)

Run the scale conversion example from a checkout with
`cargo run -p tempoch --example 02_scales`.

## License

[GNU Affero General Public License v3.0 only](LICENSE).
