# tempoch-ffi

C-compatible ABI bridge for [`tempoch`](https://github.com/Siderust/tempoch) — astronomical time primitives.

`tempoch-ffi` exposes stable carrier structs, time-scale discriminants, status codes, and
conversion functions so C and C++ consumers can construct, inspect, and convert `tempoch`
typed instants (`Time<S>`, JD, MJD, Unix, GPS) without reimplementing scale-conversion logic.

## Highlights

- `TempochInstant` POD carrier (epoch + scale tag)
- `TimeScaleId` and `TimeFormatId` C-compatible discriminants
- `extern "C"` entry points for construction, conversion, and formatting
- C header at `include/tempoch_ffi.h`

## C example

```c
#include "tempoch_ffi.h"

TempochInstant t;
tempoch_from_unix(1_700_000_000.0, &t);

TempochInstant t_tai;
if (tempoch_to_tai(&t, &t_tai) == TEMPOCH_OK) {
    /* t_tai holds the same instant in TAI */
}
```

## Rust example

```rust,no_run
use tempoch_ffi::{TempochInstant, TimeScaleId};

// constructed via the C ABI from a Unix timestamp
let raw = TempochInstant { seconds: 1_700_000_000.0, scale: TimeScaleId::Utc as u32 };
```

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
- `qtty-ffi`: C ABI for `qtty` quantities (shared numeric carriers)
- `siderust-ffi`: C ABI for `siderust` astronomy (depends on this crate)

### GNSS week migration

Rebuild against the regenerated header. The week structure now carries
an integer scale tag. Use `tempoch_time_to_tagged_gnss_week` and
`tempoch_time_from_tagged_gnss_week` with the same GNSS scale. The symbols
changed to prevent older callers from passing a smaller structure.
Only full weeks are supported. Resolve broadcast rollover before decoding.
Galileo week zero starts at 1999-08-21 23:59:47 UTC. Recompute GST week
coordinates previously derived using the UTC midnight origin.
