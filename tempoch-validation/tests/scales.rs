//! Independent scale pairs and domain guards. See data/scales/README.md.
use tempoch::{
    qtty::{Day, Second},
    *,
};
use tempoch_validation::tolerance::*;

fn coordinate<S: CoordinateScale>(hi: f64, lo: f64) -> Time<S> {
    Time::try_from_raw_j2000_seconds_split(Second::new(hi), Second::new(lo)).unwrap()
}

fn check<S: CoordinateScale>(value: Time<S>, expected: Time<S>, seconds: f64) {
    let error = (value - expected).value().abs();
    eprintln!("{} residual {error:e} s", S::NAME);
    assert!(
        error <= seconds,
        "{value:?} vs {expected:?}, residual {error:e} s exceeds {seconds:e} s"
    );
}

#[test]
fn continuous_reference_pairs() {
    let rows = include_str!("../data/scales/offsets.csv");
    assert_eq!(rows.lines().count(), 8);
    for line in rows.lines().skip(1) {
        let [t, tai, tcg, tdb, tcb, et]: [f64; 6] = line
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        macro_rules! pair {
            ($from:ty,$to:ty,$delta:expr,$limit:expr) => {
                let a = coordinate::<$from>(t, 0.);
                let b = coordinate::<$to>(t, $delta);
                check(a.to::<$to>(), b, $limit);
                check(b.to::<$from>(), a, $limit);
            };
        }
        pair!(TT, TAI, tai, CONTINUOUS_OFFSET_NS as f64 * 1e-9);
        pair!(TT, TCG, tcg, 5e-6);
        pair!(TT, TDB, tdb, TT_TDB_NS as f64 * 1e-9);
        pair!(TDB, TCB, tcb, 5e-6);
        pair!(TT, ET, et, 50e-6);
    }
}

#[test]
fn utc_leap_labels() {
    let ctx = TimeContext::new();
    let rows = include_str!("../data/scales/civil.csv");
    assert_eq!(rows.lines().count(), 6);
    for line in rows.lines().skip(1) {
        let [label, a, b]: [&str; 3] = line.split(',').collect::<Vec<_>>().try_into().unwrap();
        let tai = coordinate::<TAI>(a.parse().unwrap(), b.parse().unwrap());
        check(
            Time::<UTC>::parse_rfc3339_with(label, &ctx)
                .unwrap()
                .to::<TAI>(),
            tai,
            UTC_TAI_NS as f64 * 1e-9,
        );
        assert_eq!(
            tai.to::<UTC>()
                .try_format_rfc3339_with(FormatOptions::milliseconds(), &ctx)
                .unwrap(),
            label
        );
    }
}

#[test]
fn iers_example_and_usno_coverage() {
    let ctx = TimeContext::new();
    let (t, d) = include_str!("../data/scales/earth.csv")
        .lines()
        .nth(1)
        .unwrap()
        .split_once(',')
        .unwrap();
    let t = t.parse().unwrap();
    let ut = coordinate::<UT1>(t, 0.);
    let tt = coordinate::<TT>(t, d.parse().unwrap());
    check(ut.to_with::<TT>(&ctx).unwrap(), tt, UT1_TT_MS * 1e-3);
    check(tt.to_with::<UT1>(&ctx).unwrap(), ut, UT1_TT_MS * 1e-3);
    let at = |mjd: f64| ctx.delta_t_at(Day::new(mjd + 2_400_000.5));
    for (mjd, observed) in [(61314., true), (61314.5, false), (63871., false)] {
        assert_eq!(at(mjd).unwrap().1, DeltaTSource::Monthly { observed });
    }
    assert_eq!(at(63871.01), Err(ConversionError::Ut1HorizonExceeded));
}
