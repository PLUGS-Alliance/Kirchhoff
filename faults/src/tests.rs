//! The core's own tests, on small devices made here: each edit, each refusal, the order drawn, and the tally.

use crate::facts::Edits;
use crate::py::Refused;
use crate::{apply, review};
use pyjson::Value;

fn parsed(text: &str) -> Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(fault) => panic!("{}", fault.text()),
    }
}

fn edits() -> Edits {
    Edits {
        fixed_kinds: vec![String::from("transformer")],
        fixed_types: vec![String::from("flyback")],
        new_net_kind: String::from("low"),
        resistor_ends: String::from("ohm"),
        resistor_tolerance: String::from("1 %"),
    }
}

/// A device of three parts: a resistor between A and B, a capacitor between B and C, and a transformer.
fn small() -> Value {
    parsed(concat!(
        "{\"types\": {\"chip\": {\"kind\": \"resistor\"}, \"cap\": {\"kind\": \"capacitor\"}, \"flyback-x\": {\"kind\": \"transformer\"}},",
        " \"nets\": [{\"name\": \"A\", \"kind\": \"high\", \"amps\": \"1 A\"}, {\"name\": \"B\", \"kind\": \"low\"}, {\"name\": \"C\", \"kind\": \"low\"}],",
        " \"parts\": {\"R1\": {\"type\": \"chip\", \"value\": \"10 ohm\", \"ohms\": \"10 ohm\", \"pins\": {\"1\": \"A\", \"2\": \"B\"}},",
        " \"C1\": {\"type\": \"cap\", \"value\": \"1 nF\", \"pins\": {\"1\": \"B\", \"2\": \"C\"}},",
        " \"T1\": {\"type\": \"flyback-x\", \"pins\": {\"1\": \"A\", \"2\": \"C\"}}},",
        " \"paths\": [{\"part\": \"R1\", \"a\": \"1\", \"b\": \"2\"}, {\"part\": \"C1\", \"a\": \"1\", \"b\": \"2\"}, {\"part\": \"R1\", \"a\": \"2\", \"b\": \"1\"}],",
        " \"control\": {\"far\": [\"40 readings\", \"K\", \"design\"]}}"
    ))
}

fn made(edit: &str) -> Result<String, Refused> {
    apply(&small(), &parsed(edit), &edits()).map(|device| pyjson::dumps(&device))
}

fn refused(edit: &str) -> String {
    match made(edit) {
        Ok(_) => String::from("made"),
        Err(fault) => format!("{}: {}", fault.name(), fault.text()),
    }
}

#[test]
fn a_value_sets_the_ohms_too() {
    let device = made("[{\"op\": \"value\", \"part\": \"R1\", \"value\": \"22 ohm\"}]").ok().unwrap();
    assert!(device.contains("\"R1\": {\"type\": \"chip\", \"value\": \"22 ohm\", \"ohms\": \"22 ohm\""));
}

#[test]
fn a_transformer_keeps_its_value() {
    assert!(refused("[{\"op\": \"value\", \"part\": \"T1\", \"value\": \"1 mH\"}]") == "ValueError: a transformer is set in the stage");
}

#[test]
fn a_new_net_stands_beside_its_resistor() {
    let device = made("[{\"op\": \"pin\", \"part\": \"R1\", \"pin\": \"2\", \"net\": \"D\"}]").ok().unwrap();
    assert!(device.contains("{\"name\": \"D\", \"kind\": \"high\", \"amps\": \"1 A\"}"));
}

#[test]
fn a_removed_part_takes_its_paths_and_joins_its_nets() {
    let device = made("[{\"op\": \"remove\", \"part\": \"R1\", \"join\": [\"A\", \"B\"]}]").ok().unwrap();
    assert!(device.contains("\"paths\": [{\"part\": \"C1\", \"a\": \"1\", \"b\": \"2\"}]"));
    assert!(device.contains("\"C1\": {\"type\": \"cap\", \"value\": \"1 nF\", \"pins\": {\"1\": \"A\", \"2\": \"C\"}}"));
}

#[test]
fn an_added_resistor_has_ohms_and_a_tolerance() {
    let device = made("[{\"op\": \"add\", \"part\": \"R9\", \"type\": \"chip\", \"value\": \"1 ohm\", \"pins\": {\"1\": \"A\", \"2\": \"C\"}}]").ok().unwrap();
    assert!(device.contains("\"R9\": {\"type\": \"chip\", \"pins\": {\"1\": \"A\", \"2\": \"C\"}, \"value\": \"1 ohm\", \"ohms\": \"1 ohm\", \"tolerance\": \"1 %\"}"));
}

#[test]
fn a_number_keeps_its_mark_and_source() {
    let device = made("[{\"op\": \"control\", \"name\": \"far\", \"value\": \"20 readings\"}]").ok().unwrap();
    assert!(device.contains("\"far\": [\"20 readings\", \"K\", \"design\"]"));
}

#[test]
fn each_refusal_is_pythons() {
    assert!(refused("[{\"op\": \"value\", \"part\": \"R7\", \"value\": \"1 ohm\"}]") == "ValueError: there is no part R7");
    assert!(refused("[{\"op\": \"value\", \"value\": \"1 ohm\"}]") == "ValueError: there is no part None");
    assert!(refused("[{\"op\": \"type\", \"part\": \"R1\", \"type\": \"nobody\"}]") == "ValueError: there is no type nobody");
    assert!(refused("[{\"op\": \"pin\", \"part\": \"R1\", \"pin\": \"3\", \"net\": \"A\"}]") == "ValueError: R1 has no pin 3");
    assert!(refused("[{\"op\": \"pin\", \"part\": \"R1\", \"pin\": 2, \"net\": \"A\"}]") == "ValueError: R1 has no pin 2");
    assert!(refused("[{\"op\": \"control\", \"name\": \"near\", \"value\": \"1\"}]") == "ValueError: the program has no number near");
    assert!(refused("[{\"op\": \"paint\", \"part\": \"R1\"}]") == "ValueError: there is no edit paint");
    assert!(refused("[{\"op\": \"value\", \"part\": \"R1\"}]") == "KeyError: 'value'");
    assert!(refused("[{\"part\": \"R1\"}]") == "KeyError: 'op'");
    assert!(refused("[{\"op\": \"remove\", \"part\": \"R1\", \"join\": [\"A\"]}]") == "ValueError: not enough values to unpack (expected 2, got 1)");
    assert!(refused("[{\"op\": \"remove\", \"part\": \"R1\", \"join\": [\"A\", \"B\", \"C\"]}]") == "ValueError: too many values to unpack (expected 2)");
    assert!(refused("[{\"op\": \"value\", \"part\": [\"R1\"], \"value\": \"1 ohm\"}]") == "TypeError: unhashable type: 'list'");
}

#[test]
fn the_order_is_draws() {
    // python3 -c "import sys; sys.path.append('stages'); sys.path.insert(0, 'bench/faults'); import faults; print(faults.order(7))"
    assert!(review::order(7, 20261220, "review") == vec![4, 3, 5, 6, 0, 1, 2]);
    assert!(review::order(0, 20261220, "review").is_empty());
    assert!(review::order(1, 20261220, "review") == vec![0]);
    assert!(review::name("X", 0) == "X01" && review::name("X", 99) == "X100");
}
