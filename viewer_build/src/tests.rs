//! The core's own tests: the pieces where Rattle has to give Python's bytes, each against what Python gave.

use crate::model::{letters, turn};
use crate::page::{base64, escape};
use crate::py;

/// cos and sin of each angle that symbols.py's arcs take, as `math.cos(math.radians(a))` gives them, bit for bit.
/// `f64::to_radians` multiplies by the same constant as `math.radians`, and the almost-nearest cos and sin give
/// CPython's libm results on these angles.
#[test]
fn trig_is_python_s_on_the_arcs() {
    let rows: [(f64, u64, u64); 17] = [
        (0.0, 0x3ff0000000000000, 0x0000000000000000),
        (22.5, 0x3fed906bcf328d46, 0x3fd87de2a6aea963),
        (45.0, 0x3fe6a09e667f3bcd, 0x3fe6a09e667f3bcc),
        (67.5, 0x3fd87de2a6aea964, 0x3fed906bcf328d46),
        (90.0, 0x3c91a62633145c07, 0x3ff0000000000000),
        (112.5, 0xbfd87de2a6aea962, 0x3fed906bcf328d46),
        (135.0, 0xbfe6a09e667f3bcc, 0x3fe6a09e667f3bcd),
        (157.5, 0xbfed906bcf328d46, 0x3fd87de2a6aea965),
        (180.0, 0xbff0000000000000, 0x3ca1a62633145c07),
        (202.5, 0xbfed906bcf328d47, 0xbfd87de2a6aea961),
        (225.0, 0xbfe6a09e667f3bce, 0xbfe6a09e667f3bcc),
        (247.5, 0xbfd87de2a6aea95e, 0xbfed906bcf328d47),
        (270.0, 0xbcaa79394c9e8a0a, 0xbff0000000000000),
        (292.5, 0x3fd87de2a6aea967, 0xbfed906bcf328d45),
        (315.0, 0x3fe6a09e667f3bcb, 0xbfe6a09e667f3bce),
        (337.5, 0x3fed906bcf328d47, 0xbfd87de2a6aea95f),
        (360.0, 0x3ff0000000000000, 0xbcb1a62633145c07),
    ];
    for (a, cos, sin) in rows {
        let r = a.to_radians();
        assert!(r.cos_almost_nearest().to_bits() == cos, "cos {}", a);
        assert!(r.sin_almost_nearest().to_bits() == sin, "sin {}", a);
    }
}

#[test]
fn floor_division_and_rounding_are_python_s() {
    assert!(py::floor_div(-90, 90) == -1);
    assert!(py::floor_div(-1, 90) == -1);
    assert!(py::floor_mod(-1, 4) == 3);
    assert!(py::floor_mod(-270, 360) == 90);
    // round() takes a half to the even side.
    assert!(py::round_even(0.5) == 0);
    assert!(py::round_even(1.5) == 2);
    assert!(py::round_even(2.5) == 2);
    assert!(py::round_even(-0.5) == 0);
    assert!(py::trunc(-2.7) == -2);
}

#[test]
fn a_turn_is_drawing_s() {
    assert!(turn(1.0, 2.0, 0) == (1.0, 2.0));
    assert!(turn(1.0, 2.0, 90) == (2.0, -1.0));
    assert!(turn(1.0, 2.0, 180) == (-1.0, -2.0));
    assert!(turn(1.0, 2.0, -90) == (-2.0, 1.0));
    // round(x, 6) + 0.0 leaves no negative zero.
    let (x, y) = turn(0.0, -0.0, 90);
    assert!(x.to_bits() == 0 && y.to_bits() == 0);
}

#[test]
fn letters_of_a_reference() {
    assert!(letters("RV2") == "RV");
    assert!(letters("q12") == "Q");
    assert!(letters("12") == "");
}

#[test]
fn html_escapes_and_base64() {
    assert!(escape("a<b & \"c\">'é").ok() == Some(String::from("a&lt;b &amp; &quot;c&quot;&gt;'é")));
    assert!(base64(b"") == "");
    assert!(base64(b"f") == "Zg==");
    assert!(base64(b"fo") == "Zm8=");
    assert!(base64(b"foo") == "Zm9v");
    assert!(base64(&[0, 255, 254, 253]) == "AP/+/Q==");
}

#[test]
fn script_data_holds_no_tag_and_no_line_separator() {
    let value = pyjson::object(vec![("a", py::text("</script>\u{2028}\u{2029}é"))]);
    let data = crate::page::script_data(&value).unwrap_or_default();
    assert!(data == "{\"a\":\"\\u003c/script>\\u2028\\u2029é\"}", "{}", data);
}
