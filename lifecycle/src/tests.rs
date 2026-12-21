use crate::chance;
use crate::device;
use place::value::{f, s, Value};

#[test]
fn numbers_of_figures() {
    assert!(device::number(&s("4.7 nF")) == Some(4.7));
    // 4.7 times 1e-9, as bench_device.si multiplies: 4.700000000000001e-09 in Python too.
    assert!(device::si(&s("4.7 nF")) == Some(4.7 * 1e-9));
    assert!(device::si(&Value::List(vec![s("250 W"), s("K"), s("design")])) == Some(250.0));
    assert!(device::number(&s("no number")).is_none());
    assert!(device::si(&f(2.5)) == Some(2.5));
}

#[test]
fn marks_in_order() {
    assert!(device::worst(&["K", "E"]) == "E");
    assert!(device::worst(&["K", "?", "E"]) == "?");
}

/// Golden values from stages/common.py: the same bits.
#[test]
fn chances_as_python_gives_them() {
    assert!(chance::normal_tail(0.0) == 0.5);
    assert!(chance::normal_tail(1.6448536269514722) == 0.050000000000000024);
    assert!(chance::normal_tail(-1.0) == 0.841344746068543);
    assert!(chance::normal_tail(9.0) == 0.0);
    assert!(chance::either(&[0.5, 0.5]) == 0.75);
    assert!(chance::either(&[]) == 0.0);
    assert!(chance::detection(0.0, 10, 0.0, 10) == 1.0);
    assert!(chance::detection(10.0, 10, 0.0, 10) == 0.0);
    assert!(chance::verdict(0.49, 0.0));
    assert!(!chance::verdict(0.5, 0.0));
}

/// `common.self_test`'s checks of the detection score and the tester, on the expected counts that stages 3 and 4 grade
/// by: refusing everything or passing everything scores 0, a tester that fails every unit scores 0 however tidy its
/// papers, and craft moves a perfect catch from 0.7 to 1.
#[test]
fn the_self_test_that_run_py_ran() {
    assert!(chance::detection(0.0, 10, 10.0, 10) == 0.0);
    assert!(chance::tester(0.0, 10, 10.0, 10, 1.0).0 == 0.0);
    assert!((chance::tester(10.0, 10, 0.0, 10, 1.0).0 - 1.0).abs() < 1e-12);
    assert!((chance::tester(10.0, 10, 0.0, 10, 0.0).0 - 0.7).abs() < 1e-12);
}
