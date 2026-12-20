// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Vallés Puig, Ramon

//! Synthetic DUT1 values around the 2016 leap. Run scripts/check-portable.sh.
#![cfg_attr(target_os = "none", no_std, no_main)]

use tempoch::{
    portable::{Error, Midnight, OfflineData, Policy},
    qtty::{Day, Second},
    ExactDuration,
};

static ROWS: [Midnight; 2] = [
    Midnight {
        mjd_utc: Day::new(57753.),
        tai_minus_utc: Second::new(36.),
        ut1_minus_utc: Second::new(-0.4),
        observed: true,
    },
    Midnight {
        mjd_utc: Day::new(57754.),
        tai_minus_utc: Second::new(37.),
        ut1_minus_utc: Second::new(0.6),
        observed: true,
    },
];

fn workload(s: Second) -> Result<(), Error> {
    let table = OfflineData::new("synthetic-v1", core::hint::black_box(&ROWS))?;
    let leap = table.at_utc(Day::new(57753.), s, Policy::ObservedOnly)?;
    let next = table.at_utc(Day::new(57754.), Second::new(0.), Policy::ObservedOnly)?;
    let one = ExactDuration::from_nanos(999_999_999)
        .checked_add(ExactDuration::from_nanos(1))
        .unwrap();
    let tt = leap
        .tai
        .to_tt()?
        .shifted_by(Second::new(one.as_seconds_f64()))?;
    assert_eq!(tt.to_tai()?.raw_seconds_pair(), next.tai.raw_seconds_pair());
    let (a, b) = next.ut1.raw_seconds_pair();
    let (c, d) = leap.ut1.raw_seconds_pair();
    assert!(((a - c).value() + (b - d).value() - 1.).abs() < 1e-12);
    assert!(matches!(
        table.at_utc(Day::new(57754.), s, Policy::ObservedOnly),
        Err(Error::OutsideCoverage)
    ));
    Ok(())
}

#[cfg(not(target_os = "none"))]
fn main() {
    workload(Second::new(86400.)).unwrap();
}

#[cfg(target_os = "none")]
#[no_mangle]
pub extern "C" fn offline_entry() -> ! {
    workload(core::hint::black_box(Second::new(86400.))).unwrap();
    loop {
        core::hint::spin_loop()
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop()
    }
}
