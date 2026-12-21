# tempoch-ffi

C-compatible ABI bridge for [`tempoch`](https://github.com/Siderust/tempoch) — astronomical time primitives.

`tempoch-ffi` exposes stable carrier structs, time-scale discriminants, status codes, and
conversion functions so C and C++ consumers can construct, inspect, and convert `tempoch`
typed instants (`Time<S>`, JD, MJD, Unix, GPS) without reimplementing scale-conversion logic.

## Interchange

Keep both words of `tempoch_time_t` and the separate scale discriminant.
Pass the same live context to civil operations. A null context captures
the active data separately on each call. UTC uses the continuous TAI axis
internally. The calendar carrier uses Gregorian fields, second 60 for a
validated positive leap and a separate nanosecond field below one billion.
Scalar formats and differences return a rounded double. Unix and UTC
JD/MJD cannot encode leap seconds. Period carriers are half-open TT MJD
bounds. A reversed range, NaN or invalid tag fails validation.

```c
#include "tempoch_ffi.h"

tempoch_status_t to_tt(tempoch_time_t tai, tempoch_time_t *tt) {
    return tempoch_time_scale_convert(tai, TEMPOCH_SCALE_TAG_T_TAI,
                                     TEMPOCH_SCALE_TAG_T_TT, NULL, tt);
}
```

Check for `TEMPOCH_STATUS_T_OK` before using the output. Rust callers
can use `tempoch::tagged::TaggedTime` with a binary64-preserving codec
or `tempoch::tagged::UtcScalar::encode_lossy` with an immutable history
identifier for civil scalar interchange (feature `serde`).

## Updating the C header

Cargo builds generate `tempoch_ffi.h` in the build script's `OUT_DIR`. To
update the checked-in header after changing the C API, build from the workspace
root and copy the generated file.

```bash
set -o pipefail
package_id=$(cargo metadata --locked --no-deps --format-version 1 |
  jq -er '.packages[] | select(.name == "tempoch-ffi") | .id')
out_dir=$(cargo build --locked -p tempoch-ffi --message-format=json |
  jq -er --arg id "$package_id" 'select(.reason == "build-script-executed" and .package_id == $id) | .out_dir')
cp "${out_dir:?Missing tempoch-ffi build output}/tempoch_ffi.h" tempoch-ffi/include/
```

## Publishing Policy

The workspace release publishes this crate through the shared DevOps workflow.
The tagged FFI source must be free of unresolved soundness markers. Run
`cargo test -p tempoch-ffi --all-features` and
`cargo clippy -p tempoch-ffi -- -D warnings` when changing the C API.

## Related crates

- `tempoch`: user-facing Rust time types
- `qtty-ffi` 0.10.1: C ABI for `qtty` quantities (shared numeric carriers)
- `siderust-ffi`: C ABI for `siderust` astronomy (depends on this crate)

### GNSS week migration

Rebuild against the regenerated header. The week structure now carries
an integer scale tag. Use `tempoch_time_to_tagged_gnss_week` and
`tempoch_time_from_tagged_gnss_week` with the same GNSS scale. The symbols
changed to prevent older callers from passing a smaller structure.
Only full weeks are supported. Resolve broadcast rollover before decoding.
Galileo week zero starts at 1999-08-21 23:59:47 UTC. Recompute GST week
coordinates previously derived using the UTC midnight origin.
