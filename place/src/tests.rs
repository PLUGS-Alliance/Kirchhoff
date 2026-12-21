//! Tests that need no Python: each value here was printed once by Python (3.11, numpy 2.3) and is held here, so the
//! crate keeps the Python's numbers, formats and order of sums without Python to hand.

use crate::arr;
use crate::common;
use crate::place;
use crate::sha;
use crate::value::{self, f, fixed, general, i, obj, repr, round_to, s, Value};
use draw::{Draw, Xoshiro};

fn close(a: f64, b: f64, rel: f64) -> bool {
    (a - b).abs() <= rel * b.abs()
}

#[test]
fn sha_256_known() {
    // FIPS 180-4's own examples (NIST, "SHA-256 example", csrc.nist.gov).
    assert!(sha::hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert!(sha::hex(b"") == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    assert!(sha::hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
        == "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
    assert!(sha::short(b"abc", 12) == "ba7816bf8f01");
}

#[test]
fn repr_as_python() {
    let cases: [(f64, &str); 11] = [
        (0.1, "0.1"), (1e-05, "1e-05"), (1e16, "1e+16"), (1.2345678901234568e+17, "1.2345678901234568e+17"), (100.0, "100.0"),
        (0.0001, "0.0001"), (123.456, "123.456"), (5e-324, "5e-324"), (1.7976931348623157e+308, "1.7976931348623157e+308"),
        (-0.0, "-0.0"), (2.5, "2.5"),
    ];
    for (x, want) in cases {
        assert!(repr(x) == want);
    }
    assert!(value::float_json(f64::INFINITY) == "Infinity");
    assert!(value::float_json(f64::NEG_INFINITY) == "-Infinity");
}

#[test]
fn formats_as_python() {
    assert!(fixed(0.125, 2) == "0.12");
    assert!(fixed(2.675, 2) == "2.67");
    assert!(fixed(0.5, 0) == "0");
    assert!(fixed(1.5, 0) == "2");
    assert!(general(305.8) == "305.8");
    assert!(general(1234567.0) == "1.23457e+06");
    assert!(general(0.5e-6) == "5e-07");
    assert!(general(1e-4) == "0.0001");
    assert!(general(123456.0) == "123456");
    assert!(general(999999.5) == "1e+06");
    assert!(general(5e-324) == "4.94066e-324");
    assert!(general(300.0) == "300");
    assert!(general(-0.0) == "-0");
    assert!(round_to(123.456, 2) == 123.46);
    assert!(round_to(1e-05, 2) == 0.0);
}

#[test]
fn dumps_as_python() {
    let v = obj(vec![
        ("q", s("Québec")), ("a", Value::List(vec![i(1), f(2.0), f(f64::INFINITY)])), ("e", Value::List(Vec::new())), ("o", obj(vec![])),
    ]);
    let want = "{\n \"a\": [\n  1,\n  2.0,\n  Infinity\n ],\n \"e\": [],\n \"o\": {},\n \"q\": \"Qu\\u00e9bec\"\n}";
    assert!(v.dumps(true, true) == want);
    let w = obj(vec![("b", s("x\"y\\z\n")), ("a", Value::Null), ("t", Value::Bool(true))]);
    assert!(w.dumps(false, false) == "{\"b\": \"x\\\"y\\\\z\\n\", \"a\": null, \"t\": true}");
    let back = match value::parse(&want.replace("Infinity", "3")) {
        Ok(x) => x,
        Err(_) => panic!("no parse"),
    };
    assert!(back.at("q").text() == "Québec");
    assert!(back.at("a").list()[0].int() == 1);
}

#[test]
fn sums_in_numpy_order() {
    // numpy's pairwise sum of x[k] = (0.37 k mod 1.9) - 0.4, for 1440, 13 and 200 terms.
    let mut x = Vec::new();
    for k in 0..1440 {
        x.push(arr::py_mod(k as f64 * 0.37, 1.9) - 0.4);
    }
    assert!(arr::pairwise(&x) == 786.2000000000132);
    assert!(arr::pairwise(&x[..13]) == 6.56);
    assert!(arr::pairwise(&x[..200]) == 108.60000000000025);
}

#[test]
fn interp_as_numpy() {
    let xp = [0.0, 5.0, 6.0, 24.0];
    let fp = [0.0, 0.1, 0.4, 0.0];
    assert!(place::interp(5.25, &xp, &fp) == 0.17500000000000002);
    assert!(place::interp(5.0, &xp, &fp) == 0.1);
    assert!(place::interp(30.0, &xp, &fp) == 0.0);
}

#[test]
fn split_normal_percentiles() {
    // place.split over Draw(7, 'place-test'): 1 .. 2 .. 4 cut at 0, then 1 .. 10 .. 100 in the logarithm.
    let mut r = Xoshiro::salted(7, "place-test");
    let a = place::split(&mut r, 1.0, 2.0, 4.0, 1000, Some(0.0), None, false);
    let b = place::split(&mut r, 1.0, 10.0, 100.0, 1000, None, None, true);
    let ta = place::triple(&a);
    let tb = place::triple(&b);
    assert!(close(ta.at("p5").num(), 0.6843738191768898, 1e-15));
    assert!(close(ta.at("p50").num(), 1.9907075176394708, 1e-15));
    assert!(close(ta.at("p95").num(), 4.311311365308062, 1e-15));
    assert!(close(tb.at("p5").num(), 0.6339696029134286, 1e-14));
    assert!(close(tb.at("p50").num(), 10.15194827961247, 1e-14));
    assert!(close(tb.at("p95").num(), 185.57831880780392, 1e-14));
    let _ = r.next_u64();
}

#[test]
fn quantile_and_detection() {
    let s3 = [3.0, 1.0, 2.0];
    let sorted = common::sorted(&s3);
    assert!(common::quantile(&sorted, 0.5) == 2.0);
    assert!(common::quantile(&sorted, 0.25) == 1.5);
    assert!(common::detection(0, 10, 0, 10) == 1.0);
    assert!(common::detection(0, 10, 10, 10) == 0.0);
    assert!(common::detection(10, 10, 0, 10) == 0.0);
}

/// The self-test that `stages/run.py` ran before every run (`common.self_test`), on the Rattle's own functions: a tester
/// that fails every unit scores 0 however tidy its papers; craft moves a perfect catch from 0.7 to 1; the coverage of
/// the 90 % ranges; and the 5th, 50th and 95th percentiles of 0 to 100. Its check of `common.en` has no twin: no stage
/// uses `en`, and no Rattle crate has it.
#[test]
fn the_self_test_that_run_py_ran() {
    assert!(common::detection(0, 10, 10, 10) == 0.0);
    assert!(common::tester(0, 10, 10, 10, 1.0).0 == 0.0);
    assert!((common::tester(10, 10, 0, 10, 1.0).0 - 1.0).abs() < 1e-12);
    assert!((common::tester(10, 10, 0, 10, 0.0).0 - 0.7).abs() < 1e-12);
    let held = common::coverage(&[(0.0, 1.0, 0.5), (0.0, 1.0, 2.0)]);
    assert!(held.at("inside").int() == 1 && held.at("share").num() == 0.5);
    let mut hundred = Vec::new();
    for k in 0..101 {
        hundred.push(k as f64);
    }
    assert!(common::spread(&hundred) == (5.0, 50.0, 95.0));
}
