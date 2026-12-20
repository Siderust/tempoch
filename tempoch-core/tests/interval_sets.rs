#![cfg(feature = "alloc")]

//! Independent point-set oracle over a small integral domain.
use proptest::prelude::*;
use tempoch_core::Interval;
type I = Interval<i32>;
fn intervals(v: &[(i32, i32)]) -> Vec<I> {
    v.iter().map(|&(x, y)| I::new(x.min(y), x.max(y))).collect()
}
fn mask(v: &[I]) -> u32 {
    (0..16).fold(0, |bits, k| {
        bits | (u32::from(v.iter().any(|i| i.start() <= k && k < i.end())) << k)
    })
}
fn check(v: &[I], expected: u32) {
    assert!(v.iter().all(|i| i.start() < i.end()));
    assert!(v.windows(2).all(|p| p[0].end() < p[1].start()));
    assert_eq!(mask(v), expected);
}
proptest! {
    #[test]
    fn set_laws(xs in prop::collection::vec((0..17,0..17),0..10),ys in prop::collection::vec((0..17,0..17),0..10)){
        let (x,y)=(intervals(&xs),intervals(&ys));
        let (m,n)=(mask(&x),mask(&y));
        let (a,b)=(I::normalize(&x),I::normalize(&y));
        check(&a,m);
        assert_eq!(I::normalize(&a),a);
        assert_eq!(I::union_many(&a,&[]),a);
        assert_eq!(I::union_many(&x,&y),I::union_many(&y,&x));
        check(&I::union_many(&x,&y),m|n);
        check(&I::intersect_many(&a,&b),m&n);
        assert_eq!(I::intersect_many(&a,&b),I::intersect_many(&b,&a));
        check(&I::try_difference_many(&a,&b).unwrap(),m & !n);
        check(&I::new(0,16).complement(&a),65535 & !m);
        for u in &x{for v in &y{
            let (l,r)=(mask(&[*u]),mask(&[*v]));
            check(&u.difference(v),l & !r);
            assert_eq!(u.overlaps(v),l&r!=0);
            assert_eq!(u.contains_interval(v),r & !l==0);
        }}
    }
}
#[test]
fn touching_and_unsorted() {
    let a = [I::new(0, 2), I::new(1, 1), I::new(2, 4)];
    assert_eq!(I::intersect_many(&a, &[I::new(0, 5)]), [I::new(0, 4)]);
    assert!(I::try_difference_many(&[a[2], a[0]], &[]).is_err());
}
