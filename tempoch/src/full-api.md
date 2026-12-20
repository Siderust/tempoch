Public façade over `tempoch-core`.

The crate root exposes a scale- and format-tagged time model:

- [`Time<S, F>`] for typed instants (default `F = J2000s`)
- [`Period<S, F>`] for half-open intervals of those instants
- [`TimeSeries<S, F>`] for stepping through those instants
- [`Scale`] markers such as [`TT`], [`TAI`], [`UTC`], and [`UT1`]
- unified conversion targets via `time.to::<Target>()`, `try_to`, and
  `to_with`
- [`constats`] for epoch [`Time`] helpers plus canonical astronomical
  `qtty::Day` / `qtty::Second` facts

## `no_std`

Feature flags match [`tempoch_core`]: default `std` (implies `alloc`),
or `default-features = false, features = ["alloc"]` for a `no_std` + heap
build (including bare-metal targets).
