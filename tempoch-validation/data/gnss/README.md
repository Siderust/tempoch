# GNSS ICD reference points

This directory contains check points derived from the published ICDs:

The rows in `epochs.csv` use GPS week zero (IS-GPS-200 Rev. R §3.3.4),
the same origin for QZSS, and BeiDou ICD-OS 2.1 §5.2 for BDT.
[Galileo OS SIS ICD §5.1.2](https://www.gsc-europa.eu/sites/default/files/Galileo_OS_SIS_ICD_1.3.pdf#page=57)
places GST week zero at 1999-08-21 23:59:47 UTC, 13 seconds before UTC
midnight. GPS rollover rows sample UTC midnight, after the system boundary.

CSV schema (all GNSS epoch files):

```
label,scale,utc_iso,tai_minus_utc_s,nominal_tai_minus_scale_s
```

- `label` — human-readable description of the check point.
- `scale` — `GPST`, `GST`, `BDT`, or `QZSST`.
- `utc_iso` — civil UTC label (ISO 8601 `YYYY-MM-DDTHH:MM:SSZ`).
- `tai_minus_utc_s` — leap seconds in effect at this UTC instant (per the
  IERS UTC-TAI history).
- `nominal_tai_minus_scale_s` — nominal fixed offset (19 s for GPST/GST/QZSST,
  33 s for BDT).

All values are exact integers per the ICDs at the respective epochs.
