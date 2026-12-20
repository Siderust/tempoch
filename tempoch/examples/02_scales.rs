use tempoch::qtty::Second;
use tempoch::{
    J2000s, JulianDate, Time, TimeContext, J2000_JD_TT_DAY, JD, TAI, TCB, TCG, TDB, TT, UT1, UTC,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ctx = TimeContext::new();
    let tt = JulianDate::<TT>::new(J2000_JD_TT_DAY.value()).to_j2000s();

    let tai: Time<TAI> = tt.to::<TAI>();
    let utc: Time<UTC> = tt.to::<UTC>();
    let ut1: Time<UT1> = tt.to_with::<UT1>(&ctx)?;
    let tdb: Time<TDB> = tt.to::<TDB>();
    let tcg: Time<TCG> = tt.to::<TCG>();
    let tcb: Time<TCB> = tt.to::<TCB>();

    println!("TT  JD  : {:.9}", tt.to::<JD>());
    println!("TAI JD  : {:.9}", tai.to::<JD>());
    println!("UT1 JD  : {:.9}", ut1.to::<JD>());
    println!("TDB JD  : {:.9}", tdb.to::<JD>());
    println!("TCG JD  : {:.9}", tcg.to::<JD>());
    println!("TCB JD  : {:.9}", tcb.to::<JD>());
    println!("UTC     : {}", utc.try_to_chrono_with(&ctx)?);
    println!(
        "TT-TAI  : {:.6}",
        tt.to::<J2000s>().raw() - tai.to::<J2000s>().raw()
    );
    println!(
        "TT-UT1  : {:.6}",
        tt.to::<J2000s>().raw() - ut1.to::<J2000s>().raw()
    );
    println!("GPS week: {:?}", tt.to::<tempoch::GPST>().to_gnss_week()?);
    println!("ET JD   : {:.9}", tt.to::<tempoch::ET>().to::<JD>());
    assert!(
        (tt.to::<J2000s>().raw() - tai.to::<J2000s>().raw() - Second::new(32.184)).abs()
            < Second::new(1e-9)
    );
    Ok(())
}
