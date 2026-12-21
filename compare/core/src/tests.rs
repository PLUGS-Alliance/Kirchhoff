//! The core against bench/compare.py's own regular expressions, run by Python 3.11.3 on the circuit check's deck of a
//! quick run (steady.cir, with its two long lines of points cut to their first five rows and last two) and on made-up
//! lines.

use crate::{angle, blocks, gates, kept};

const STEADY: &str = include_str!("steady.cir");

#[test]
fn the_circuit_check_s_orders_are_read_as_python_reads_them() {
    let theirs = blocks(STEADY);
    assert!(theirs.len() == 139, "{}", theirs.len());
    let found = gates(&theirs);
    assert!(found.len() == 6);
    assert!(found[0].0.as_str() == "Q1" && found[0].1.len() == 404);
    assert!(found[1].0.as_str() == "Q2" && found[1].1.len() == 404);
    assert!(found[2].0.as_str() == "Q3" && found[2].1.len() == 80);
    assert!(found[3].0.as_str() == "Q4" && found[3].1.len() == 140);
    assert!(found[4].0.as_str() == "Q5" && found[4].1.len() == 140);
    assert!(found[5].0.as_str() == "Q6" && found[5].1.len() == 80);
    match angle(&theirs[106]) {
        Ok(x) => assert!(x == 0.5000000200000017, "{}", x),
        Err(why) => panic!("{}", why),
    }
}

#[test]
fn the_deck_keeps_what_python_keeps() {
    let lines: Vec<String> = ["* title", "Vqa1g qa1_g 0 PWL(0 0)", "VQa1g x", "Vway1 a b", "Sqa1 qa1_s n2 wayp 0 switch", "Sqb2 x y wayn 0 switch", "Sqb2 x y wayq 0 switch", "SQb2 x y wayp 0 switch", "Sq x y wayp 0 switch", "Rx a b 1", "Vqg a", "Vq1g a"].iter().map(|l| String::from(*l)).collect();
    let made = kept(&lines, &[(String::from("Qx"), String::from("VQxg a"))]);
    let wanted = ["* title", "VQa1g x", "Sqa1 qa1_s n2 qa1_g 0 switch", "Sqb2 x y qb2_g 0 switch", "Sqb2 x y wayq 0 switch", "SQb2 x y wayp 0 switch", "Sq x y wayp 0 switch", "Rx a b 1", "Vqg a", "VQxg a"];
    assert!(made.len() == wanted.len(), "{}", made.len());
    let mut k = 0;
    while k < wanted.len() {
        assert!(made[k].as_str() == wanted[k], "{}", made[k]);
        k += 1;
    }
}
