"""Regenerate local numerical fixtures. No network, external kernels or tempoch."""
from pathlib import Path
import erfa
import spiceypy as spice

assert erfa.__version__ == "2.0.1.5" and erfa.version.erfa_version == "2.0.1"
assert spice.__version__ == "8.4.0" and spice.tkvrsn("TOOLKIT") == "CSPICE_N0067"
root = Path(__file__).parent
spice.kclear()
# NAIF0012 time constants required by UNITIM for the TDT -> ET pair.
for key, values in {"DELTA_T_A": [32.184], "K": [1.657e-3], "EB": [0.01671],
                    "M": [6.239996, 1.99096871e-7]}.items():
    spice.pdpool("DELTET/" + key, values)

with (root / "offsets.csv").open("w", encoding="ascii", newline="") as out:
    print("seconds,tai_minus_tt,tcg_minus_tt,tdb_minus_tt,tcb_minus_tdb,et_minus_tt", file=out)
    for jd in (2305447.5, 2443144.5, 2451545., 2451545.125, 2457754.5, 2460000.5, 2524598.5):
        t = int((jd - 2451545.) * 86400)
        # Each pair uses the same numerical source JD, on its own source scale.
        def delta(function):
            a, b = function(jd, 0.)
            return ((a - jd) + b) * 86400
        dtr = erfa.dtdb(jd, 0., 0., 0., 0., 0.)
        print(t, delta(erfa.tttai), delta(erfa.tttcg), dtr, delta(erfa.tdbtcb),
              spice.unitim(t, "TDT", "ET") - t, sep=",", file=out)

with (root / "civil.csv").open("w", encoding="ascii", newline="") as out:
    print("utc,integral_tai_seconds,residual_tai_seconds", file=out)
    for y,m,d,h,minute,second in [(1972,1,1,0,0,0), (2000,1,1,12,0,0),
            (2016,12,31,23,59,59), (2016,12,31,23,59,60.125), (2017,1,1,0,0,0)]:
        utc = erfa.dtf2d("UTC", y,m,d,h,minute,second)
        a,b = erfa.utctai(*utc)
        label = f"{y:04}-{m:02}-{d:02}T{h:02}:{minute:02}:{second:06.3f}Z"
        print(label, int((a-2451545.)*86400), b*86400, sep=",", file=out)

# SOFA Time Scale cookbook 4.4, IERS DUT1 at this UTC label.
utc = erfa.dtf2d("UTC", 2006,1,15,21,24,37.5)
ut1 = erfa.utcut1(*utc, 0.3341)
tt = erfa.taitt(*erfa.utctai(*utc))
with (root / "earth.csv").open("w", encoding="ascii", newline="") as out:
    print("ut1_seconds,tt_minus_ut1", file=out)
    print(((ut1[0]-2451545.)+ut1[1])*86400,
          ((tt[0]-ut1[0])+(tt[1]-ut1[1]))*86400, sep=",", file=out)
