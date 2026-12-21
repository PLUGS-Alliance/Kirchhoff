//! The golden values. Each was printed by `python3 stages/draw.py` and the lines beside it; a test fails if the Rattle
//! and the Python part ways.

use crate::{fnv1a, ndtri, seeded, splitmix_mix, splitmix_state, Draw, Xoshiro};

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs().max(1e-300)
}

#[test]
fn splitmix_from_zero() {
    // The reference code's first two words from a state of 0 (Vigna, splitmix64.c).
    let a = splitmix_state(0);
    assert_eq!(splitmix_mix(a), 0xE220A8397B1DCDAF);
    assert_eq!(splitmix_mix(splitmix_state(a)), 0x6E789E6AA1B965F4);
}

#[test]
fn fnv_known() {
    assert_eq!(fnv1a(b""), 0xCBF29CE484222325);
    assert_eq!(fnv1a(b"a"), 0xAF63DC4C8601EC8C);
    assert_eq!(fnv1a(b"7:house"), 0xc565c066823dd5d8);
    assert_eq!(fnv1a("8:Qu\u{e9}bec".as_bytes()), 0xbc4697028df538a5);
}

#[test]
fn seed_seven() {
    assert_eq!(seeded(7), (0x63cbe1e459320dd7, 0x044c3cd7f43c661c, 0xe6984080bab12a02, 0x953aeb70673e29cb));
    let mut d = Xoshiro::new(7);
    assert_eq!(d.next_u64(), 0xb358faf74ef9765a);
    assert_eq!(d.next_u64(), 0x475c3d964f482cd2);
    assert_eq!(d.next_u64(), 0xd6f1d349952c7996);
    assert_eq!(d.next_u64(), 0xfb2938731e807240);
    let mut k = 4;
    let mut last = 0;
    while k < 1000 {
        last = d.next_u64();
        k += 1;
    }
    assert_eq!(last, 0xd8df721ab4271195);
}

#[test]
fn salted() {
    let mut d = Xoshiro::salted(7, "house");
    assert_eq!(d.next_u64(), 0x5cb106cca8f2679c);
    assert_eq!(d.next_u64(), 0xc84878ad537bd4fd);
}

#[test]
fn uniforms_exact() {
    let mut d = Xoshiro::salted(7, "uniform");
    assert_eq!(d.random().to_bits(), 0x3fd8bfa908562796);
    assert_eq!(d.random().to_bits(), 0x3fd6ae3108f1caae);
    assert_eq!(d.random().to_bits(), 0x3fd8409f82c84372);
    assert_eq!(d.random().to_bits(), 0x3fef275a08646218);
}

#[test]
fn normals_close() {
    let mut d = Xoshiro::salted(7, "normal");
    let want = [-0.4174861074034332, 1.0201123561397027, 0.4531791589213962, -0.03430421880931348];
    for w in want {
        assert!(close(d.standard_normal(), w, 1e-15));
    }
}

#[test]
fn mixed_stream() {
    let mut d = Xoshiro::salted(7, "mixed");
    assert_eq!(d.next_u64(), 5904004965330355256);
    assert!(close(d.random(), 0.9402964138367955, 0.0));
    assert!(close(d.uniform(2.0, 5.0), 3.02637639535571, 0.0));
    assert!(close(d.standard_normal(), 2.0249543788184, 1e-15));
    assert!(close(d.normal(10.0, 2.0), 11.881428667815875, 1e-15));
    assert_eq!(d.below(7), 0);
    assert_eq!(d.integers(-3, 4), 0);
    assert_eq!(d.choice(3), 1);
}

#[test]
fn below_each() {
    let n = [1, 3, 10, 1000];
    let want = [0, 2, 8, 896];
    let mut k = 0;
    while k < 4 {
        assert_eq!(Xoshiro::salted(7, "below").below(n[k]), want[k]);
        k += 1;
    }
}

#[test]
fn as241_quantiles() {
    // Quantiles to 17 digits: AS 241 holds them to 1e-15.
    assert!(close(ndtri(0.9), 1.2815515655446004, 1e-15));
    assert!(close(ndtri(0.95), 1.6448536269514727, 1e-15));
    assert!(close(ndtri(0.975), 1.9599639845400542, 1e-15));
    assert!(close(ndtri(0.999), 3.0902323061678132, 1e-15));
    assert!(close(ndtri(1e-10), -6.3613409024040557, 1e-15));
    assert_eq!(ndtri(0.5), 0.0);
    // Python's values in each branch: the central one exactly, the tails to 1e-15.
    assert_eq!(ndtri(0.75), 0.6744897501960817);
    assert!(close(ndtri(0.02425), -1.9729610513118845, 1e-15));
    assert!(close(ndtri(0.97575), 1.9729610513118847, 1e-15));
    assert!(close(ndtri(1.1102230246251565e-16), -8.209536151601386, 1e-15));
    assert!(close(ndtri(1e-300), -37.0470962993612, 1e-15));
    assert_eq!(ndtri(1.1102230246251565e-16), -ndtri(1.0 - 1.1102230246251565e-16));
}
