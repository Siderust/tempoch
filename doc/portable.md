# Portable time profile, revision 1

Select the profile on the consumer dependency. Cargo unifies features across
dependencies, so inspect the target graph of the final application.

```toml
[dependencies]
tempoch = { path = "../tempoch/tempoch", default-features = false }
```

| Features on tempoch or tempoch-core | Available operations | Requirements |
| --- | --- | --- |
| none | ExactDuration, portable split coordinates, TAI ↔ TT, supplied UTC → TAI and UT1 | core, affn and qtty with portable math |
| alloc | Adds Time, archive tables, TimeContext, calendar formats, periods and series | heap and pointer atomics for shared data |
| serde | Includes alloc and typed serialization | heap |
| std (default) | Full host API, Chrono clock support and synchronized active snapshots | OS and heap |
| runtime-data-fetch | Adds Archive cache, refresh and download | std, filesystem and network for refresh |

TimeContext captures an Arc. Default conversions may acquire a new snapshot.
Host active state uses OnceLock and RwLock. The alloc build can use bundled data
without system time. The portable module reads neither global state nor a clock.
It takes typed inputs and immutable borrowed slices. No Archive, Chrono, text
parser, global allocator, update service or unrelated time series are required
in the minimal target graph. Generate and verify table contents off-device.
Retain the revision string with results and enforce data freshness in the caller.

## Offline data contract

The [executable example](../tempoch/examples/08_offline.rs) uses synthetic DUT1
around the December 2016 leap. Pass consecutive UTC midnight MJDs starting at
or after 41317 (1972-01-01) and seconds since midnight separately. Integer
MJD must fit i32. Rows give integral TAI−UTC in [10, 255] seconds, DUT1
(UT1−UTC) in SI seconds and observation status. `OfflineData::new` requires
|DUT1| ≤ 0.9 s at every supplied midnight. To accept continuous UTC data, use
`OfflineData::new_with_dut1_policy(revision, rows, Dut1Policy::ContinuousUtc)`.
This allows |DUT1| ≤ 3600 s from 2027-05-20 (MJD 61545) inclusive and retains
the 0.9 s limit for earlier rows, following [CGPM Resolution 5 (2026)].
Out-of-limit rows return `Error::InvalidTable`.

The supplied TAI−UTC offsets determine day lengths and leap labels. The
effective date of the DUT1 policy introduces neither a leap label nor a
TAI−UTC step. Only zero or positive one-second offset steps are supported.
Adjacent UT1−TAI changes of 0.5 s or more are rejected to catch
discontinuities. These structural checks leave authentication of leap
announcements, dates, predictions and absolute offsets to the supplier.

[CGPM Resolution 5 (2026)]: https://www.bipm.org/en/cgpm-2026/resolution-5

Validation scans the slice once. Lookup uses a direct day index and constant
working storage. Exact midnights use one row, including the last. Interior
samples require both endpoints. Select ObservedOnly to reject any contributing
prediction. Missing days, invalid labels and extrapolation fail. A leap day
admits elapsed seconds in [0, 86401). Other days end before 86400.

UT1−TAI is interpolated linearly using elapsed seconds divided by the actual
day length, then converted back to DUT1 with the active offset. This shares the
host interpolation kernel. The host fractional civil MJD uses nominal days,
so a fraction of a leap day is not an elapsed-seconds input. The supplied
daily sampling, interpolation and forecast error limit accuracy. There is no
monthly fallback, pre-1972 rate model, polar motion or independent forecast
accuracy guarantee. Use TAI for elapsed arithmetic. Split coordinates retain
the residual of floating additions, while ExactDuration counts nanoseconds.

## Reproduce the checks

Use Rust stable, jq and GNU binutils on Linux. From the repository root run

```sh
rustup target add thumbv7em-none-eabihf riscv32imac-unknown-none-elf
bash scripts/check-portable.sh
cargo check --locked -p tempoch-core -p tempoch --target thumbv7em-none-eabihf --no-default-features --features alloc,serde
cargo test --locked -p tempoch-core offline_ut1_matches_daily_context
```

Host execution checks both profiles, split TT parity, invalid rows, observed
boundaries, leap labels and range failures. The synthetic daily comparison uses
1 ps tolerance on the small offset after split subtraction, allowing binary64
rounding. The TT and leap-midnight comparisons require identical pairs.

Both bare-metal targets get a release library and a directly linked no_std
consumer with panic abort and size optimization. Host proc macros are excluded
from the target feature check. The link keeps the workload reachable and
supplies no allocator. CI checks the entry point, allocator and unresolved
symbols, and prints section and ELF sizes. Cortex-M alloc + serde is separately
compile-checked. See the PR for toolchain and measured sizes.

The ELF has no board startup or memory map. These checks do not establish
device execution, stack use, flash partition fit or timing. ESP32, hardware and
emulation remain unqualified. The local CI script can be invoked from the
shared workflow once [DevOps #23](https://github.com/Siderust/DevOps/issues/23)
is available.
