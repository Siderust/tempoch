# Independent time references

Run `cargo test --locked --offline -p tempoch-validation --test scales -- --nocapture`
with dependencies cached. Each test checks both directions from independent
coordinates. The generator does not import tempoch. To reproduce the CSVs
from this directory on Linux x86_64 with CPython 3.14, use a clean environment.

```sh
python3 -m venv /tmp/tempoch-vectors
/tmp/tempoch-vectors/bin/pip install numpy==2.5.5 pyerfa==2.0.1.5 spiceypy==8.4.0
/tmp/tempoch-vectors/bin/python generate.py
git diff -- '*.csv'
```

All offsets are seconds. The source coordinate in each column is the
same numerical count from JD 2451545.0 on the named input scale. These
are sample acceptance budgets, not new accuracy guarantees between points.

| File and requirements | Independent authority and input | Absolute acceptance in either direction |
|---|---|---|
| offsets.csv, TEMP-009/010 | [ERFA 2.0.1](https://github.com/liberfa/erfa/tree/v2.0.1) TT to TAI, TT to TCG and TDB to TCB, including both documented TT model limits, J2000 and a fractional day | 1 ns for the defining constant. 5 µs for linear transforms allows two binary64 ULPs at the largest coordinate plus origin rounding. |
| offsets.csv, TEMP-010/025 | ERFA dtdb, geocentre (zero u and v), versus the seven-term TT model | 10 µs truncation budget. No topocentric claim. |
| offsets.csv, TIME-005 | [NAIF UNITIM](https://naif.jpl.nasa.gov/pub/naif/toolkit_docs/C/cspice/unitim_c.html), CSPICE N0067 TDT to ET using the four time parameters from [NAIF0012](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/lsk/naif0012.tls) | 50 µs interoperability screen for these cases. The single-anomaly model omits periodic corrections of tens of µs, unlike tempoch ET which aliases TDB. This does not certify kernel equivalence. |
| civil.csv, TEMP-025 | ERFA dtf2d and utctai, built-in leap history, TAI in two parts. Includes the 1972 start and the 2016 leap. | 1 ns for split TAI, exact civil labels at requested millisecond precision. |
| earth.csv, TEMP-012 | IERS DUT1 +0.3341 s in [SOFA Time Scale cookbook §4.4](https://static1.squarespace.com/static/68caa251ae552a6213e8764b/t/68d3e216e1cf0121bd4273a6/1758716438331/sofa_ts_c.pdf#page=27), 2006-01-15 21:24:37.5 UTC, ERFA utcut1 versus utctai and taitt | 15 ms existing observed monthly interpolation budget. A single observed point cannot establish long-term or forecast accuracy. |

The offline USNO monthly model under test is the Archive 0.3.1 snapshot
dated 2026-12-21T13:19:42 UTC. Its `src/time/eop/raw/time_data.provenance.toml` identifies
the observed and predicted inputs by SHA-256, respectively
`7396fcfdad33856b5242f288887678d75f3803494fa79394bc02f37eb99efc1e` and
`5d864fddd30b2c64d2a86d3debbb25604eb5de44370c96bccf2abd5463f3db08`.
The observed cutoff and final prediction tests check policy only. Revisit
these pins on Archive upgrades. GNSS references remain in [gnss](../gnss/README.md).

## Use and distribution (DATA-003/004/005)

These locally calculated numerical facts and the original selection and
generator are distributed with tempoch under AGPL-3.0-only. No external
source code, kernels, tables, manuals or software binaries are included.
The single published DUT1 fact and defining time constants are numerical
inputs, not extracts of a distributed time series. No new redistribution
of IERS/USNO data is authorized here. Exclude bulk imports pending separate rights review.

Regeneration uses PyERFA (PyERFA developers, BSD-3-Clause),
[ERFA](https://github.com/liberfa/erfa/blob/v2.0.1/LICENSE) (NumFOCUS,
BSD-3-Clause), NumPy (NumPy developers, BSD-3-Clause), SpiceyPy
(Andrew Annex and contributors, MIT) and JPL/Caltech CSPICE under
[NAIF rules](https://naif.jpl.nasa.gov/naif/rules.html). Local use and
commercial computation are permitted under their respective terms.
Retain upstream notices with any separate tool distributions and observe
NAIF restrictions including export rules. The project does not relicense
these tools or imply endorsement. SPICE credit goes to NAIF/JPL, Acton (1996),
Planetary and Space Science 44, 65–70.
