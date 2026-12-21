use crate::{at_least_zero, share, verdict};

#[test]
fn the_verdict_reads_the_reference_only() {
    assert!(verdict(0.285, 0.004));
    assert!(!verdict(0.5, 0.0));
    assert!(!verdict(0.0, 0.5));
    assert!(!verdict(f64::NAN, 0.0));
}

#[test]
fn as_python_clamps() {
    // max(0.0, x) and max(0.0, min(1.0, x)), bit for bit, as Python 3 gives them.
    assert!(at_least_zero(-0.0).to_bits() == 0);
    assert!(at_least_zero(f64::NAN).to_bits() == 0);
    assert!(at_least_zero(0.25) == 0.25);
    assert!(at_least_zero(-3.0) == 0.0);
    assert!(share(1.5) == 1.0);
    assert!(share(f64::NAN) == 1.0);
    assert!(share(-0.5).to_bits() == 0);
    assert!(share(0.744) == 0.744);
    assert!(share(1.0) == 1.0);
}
