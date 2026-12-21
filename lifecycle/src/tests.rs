use crate::device;
use place::value::{f, s, Value};

#[test]
fn numbers_of_figures() {
    assert!(device::number(&s("4.7 nF")) == Some(4.7));
    assert!(device::si(&s("4.7 nF")) == Some(4.7e-9));
    assert!(device::si(&Value::List(vec![s("250 W"), s("K"), s("design")])) == Some(250.0));
    assert!(device::number(&s("no number")).is_none());
    assert!(device::si(&f(2.5)) == Some(2.5));
}

#[test]
fn marks_in_order() {
    assert!(device::worst(&["K", "E"]) == "E");
    assert!(device::worst(&["K", "?", "E"]) == "?");
}
