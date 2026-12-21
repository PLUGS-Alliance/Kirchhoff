//! The core against Python's own answers (golden.rs, written by spoil/make_goldens.py with tests/stations.py): each
//! spoiled device file, board and answer of ngspice, byte for byte by its SHA-256, the titles, what the twin's words
//! come to, and the tally's lines.

use crate::board::{self, Board, Rules};
use crate::device;
use crate::golden;
use crate::raw::{self, Change};
use crate::report::{judged, lines, Ended};
use crate::tally::tally;
use pyjson::Value;

fn load(text: &str) -> Value {
    match pyjson::loads(text) {
        Ok(value) => value,
        Err(why) => panic!("a golden is not JSON: {}", why.text()),
    }
}

fn list(value: &Value) -> &Vec<Value> {
    value.items().expect("a list")
}

fn at<'a>(value: &'a Value, name: &str) -> &'a Value {
    value.get(name).expect(name)
}

fn text(value: &Value) -> String {
    String::from(value.as_text().expect("a text"))
}

fn whole(value: &Value) -> i128 {
    match pyjson::number(value) {
        Some(pyjson::Num::Int(n)) => n,
        _ => panic!("not a whole number"),
    }
}

fn hex(bytes: &[u8]) -> String {
    sha256::hex(bytes)
}

#[test]
fn tally_counts() {
    let cases = [(true, true), (true, false), (false, true), (false, false), (false, false), (true, false)];
    assert!(tally(&cases) == (3, 3, 2, 1));
    assert!(tally(&[]) == (0, 0, 0, 0));
}

#[test]
fn device_files_as_python_writes_them() {
    let spoiled = load(golden::SPOILED);
    let design = load(golden::DEVICE);
    let shas = load(golden::DEVICE_SHAS);
    let mut k = 0;
    for group in ["schematic", "devices"] {
        for case in list(at(at(&spoiled, group), "cases")) {
            let d = device::spoiled(&design, list(at(case, "edits"))).expect("the edits apply");
            assert!(hex(pyjson::dumps(&d).as_bytes()) == text(&list(&shas)[k]), "{} case {}", group, text(at(case, "title")));
            k += 1;
        }
    }
    assert!(k == list(&shas).len());
}

#[test]
fn device_edit_errors() {
    let mut d = load(r#"{"parts": {"R1": {"ohms": "1 kohm"}}, "types": {"t": {"pins": [{"pin": "1"}, {"pin": 2}]}}}"#);
    let missing = load(r#"{"set": ["parts", "R9"], "to": {"ohms": "2 kohm"}}"#);
    assert!(device::edit(&mut d, &missing) == Err(String::from("KeyError: 'R9'")));
    // A whole number matches a float of the same value, as Python's == has it.
    let where_ = load(r#"{"set_where": ["types", "t", "pins"], "field": "pin", "is": 2.0, "to": {"max": "100 V"}}"#);
    device::edit(&mut d, &where_).expect("set_where");
    assert!(pyjson::dumps(&d) == r#"{"parts": {"R1": {"ohms": "1 kohm"}}, "types": {"t": {"pins": [{"pin": "1"}, {"pin": 2, "max": "100 V"}]}}}"#);
    let unknown = load(r#"{"paint": ["parts"]}"#);
    assert!(device::edit(&mut d, &unknown).is_err());
}

#[test]
fn boards_as_python_writes_them() {
    let spoiled = load(golden::SPOILED);
    let group = at(&spoiled, "board");
    let made = Board::new(board::read(golden::BOARD).expect("the board"), Rules::read(group).expect("the rules")).expect("a board");
    let shas = load(golden::BOARD_SHAS);
    let cases = list(at(group, "cases"));
    assert!(cases.len() == list(&shas).len());
    let mut k = 0;
    while k < cases.len() {
        let e = made.spoiled(at(&cases[k], "edit")).expect("the edit applies");
        assert!(hex(board::text(&e).as_bytes()) == text(&list(&shas)[k]), "board case {}", text(at(&cases[k], "title")));
        k += 1;
    }
}

/// An answer of ngspice: its header and its rows, the numbers as they lie in the file.
struct Answer {
    header: raw::Header,
    head: Vec<u8>,
    columns: Vec<Vec<f64>>,
}

impl Answer {
    fn new(head: &str, step: f64) -> Answer {
        let header = raw::header(head.as_bytes()).expect("a header").expect("Binary:");
        assert!(header.at == head.len());
        let mut columns = Vec::new();
        let mut j = 0;
        while j < header.names.len() {
            let mut column = Vec::new();
            let mut i = 0;
            while i < header.rows {
                column.push(if j == 0 {
                    i as f64 / step
                } else {
                    (((i * 7 + j * 13) % 101) as f64 - 50.0) / 8.0 * j as f64
                });
                i += 1;
            }
            columns.push(column);
            j += 1;
        }
        Answer { header, head: head.as_bytes().to_vec(), columns }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut out = self.head.clone();
        let mut i = 0;
        while i < self.header.rows {
            for column in &self.columns {
                out.extend_from_slice(&column[i].to_le_bytes());
            }
            i += 1;
        }
        out
    }
}

#[test]
fn answers_of_ngspice_as_python_changes_them() {
    let spoiled = load(golden::SPOILED);
    let group = at(&spoiled, "circuit");
    let mut hard = Answer::new(golden::HARD_HEADER, 1000.0);
    let mut island = Answer::new(golden::ISLAND_HEADER, 500.0);
    let pristine = load(golden::PRISTINE);
    assert!(hex(&hard.bytes()) == text(&list(&pristine)[0]));
    assert!(hex(&island.bytes()) == text(&list(&pristine)[1]));
    let where_ = at(group, "opened");
    let opened = raw::opened(golden::DECK, &text(at(where_, "line")), whole(at(where_, "word")) as usize).expect("opened");
    assert!(opened == 0.1000699208417608);
    let currents = at(group, "currents");
    let shas = load(golden::CIRCUIT_SHAS);
    let titles = load(golden::CIRCUIT_TITLES);
    let cases = list(at(group, "cases"));
    let mut k = 0;
    while k < cases.len() {
        let case = &cases[k];
        let file = text(at(case, "file"));
        let which = at(case, "column");
        let name = match which.as_text() {
            Some(name) => String::from(name),
            None => {
                let from = if text(at(which, "largest_current")).as_str() == "hard.raw" { &hard } else { &island };
                let amps = raw::currents(&from.header, &text(at(currents, "starts")), &text(at(currents, "holds"))).expect("currents");
                let every = whole(at(currents, "every")) as usize;
                let mut swings = Vec::new();
                for &j in &amps {
                    let mut seen = Vec::new();
                    let mut i = 0;
                    while i < from.header.rows {
                        seen.push(from.columns[j][i]);
                        i += every;
                    }
                    swings.push(raw::largest_swing(&seen));
                }
                from.header.names[amps[raw::first_greatest(&swings).expect("a current")]].clone()
            }
        };
        assert!(text(at(case, "title")).replace("{column}", &name) == text(&list(&titles)[k]));
        let change = raw::read_change(at(case, "change")).expect("a change");
        let answer = if file.as_str() == "hard.raw" { &mut hard } else { &mut island };
        let c = raw::column(&answer.header, &name).expect("the column");
        let time = raw::column(&answer.header, &text(at(group, "time"))).expect("the time");
        let kept = answer.columns[c].clone();
        let normals = vec![0.0; kept.len()];
        answer.columns[c] = raw::changed(&kept, &answer.columns[time], opened, &normals, &change);
        let want = list(&list(&shas)[k]);
        if raw::noisy(&change) {
            // The draws are not numpy's: there is no golden for the noise.
            assert!(text(&want[0]).is_empty());
        } else {
            assert!(hex(&hard.bytes()) == text(&want[0]), "case {}", text(&list(&titles)[k]));
            assert!(hex(&island.bytes()) == text(&want[1]), "case {}", text(&list(&titles)[k]));
        }
        let answer = if file.as_str() == "hard.raw" { &mut hard } else { &mut island };
        answer.columns[c] = kept;
        k += 1;
    }
}

#[test]
fn column_changes() {
    let column = [1.0, 2.0, 3.0, 4.0, 5.0];
    let time = [0.0, 0.1, 0.2, 0.3, 0.4];
    let none = [0.0; 5];
    assert!(raw::changed(&column, &time, 0.0, &none, &Change::Roll(2)) == vec![4.0, 5.0, 1.0, 2.0, 3.0]);
    assert!(raw::changed(&column, &time, 0.0, &none, &Change::Roll(-1)) == vec![2.0, 3.0, 4.0, 5.0, 1.0]);
    assert!(raw::changed(&column, &time, 0.0, &none, &Change::ZeroEvery(2)) == vec![0.0, 2.0, 0.0, 4.0, 0.0]);
    assert!(raw::changed(&column, &time, 0.1, &none, &Change::ZeroAfterOpen(0.15)) == vec![1.0, 2.0, 3.0, 0.0, 0.0]);
    let nan = raw::changed(&column, &time, 0.0, &none, &Change::NanAtMiddle);
    assert!(nan[2].is_nan() && nan[1] == 2.0);
    assert!(raw::changed(&column, &time, 0.0, &[1.0, -1.0, 0.0, 2.0, 0.5], &Change::NoisePlus(0.5)) == vec![1.5, 1.5, 3.0, 5.0, 5.25]);
    assert!(raw::largest_swing(&[1.0, -3.0, 2.0]) == 3.0);
    assert!(raw::largest_swing(&[1.0, f64::NAN, 2.0]).is_nan());
    assert!(raw::first_greatest(&[1.0, 3.0, 3.0]) == Some(1));
    assert!(raw::first_greatest(&[f64::NAN, 3.0]) == Some(0));
    assert!(raw::first_greatest(&[]).is_none());
}

#[test]
fn what_the_twin_said() {
    for one in list(&load(golden::JUDGED)) {
        let one = list(one);
        let said = pyjson::strip(&format!("{}{}", text(&one[1]), text(&one[2]))).to_string();
        let got = judged(whole(&one[0]) as u64, &said);
        if one[3].truthy() {
            let (refused, why) = got.expect("a verdict");
            assert!(refused == one[4].truthy());
            assert!(why == text(&one[5]), "{:?} came to {:?}", said, why);
        } else {
            assert!(got.is_none());
        }
    }
}

#[test]
fn the_tally_lines() {
    for one in list(&load(golden::TALLIES)) {
        let one = list(one);
        let mut ended = Vec::new();
        for result in list(&one[1]) {
            let result = list(result);
            ended.push(Ended { title: text(&result[0]), faulty: result[1].truthy(), refused: result[2].truthy(), why: text(&result[3]) });
        }
        let (said, missed) = lines(&text(&one[0]), &ended).expect("lines");
        let mut printed = String::new();
        for line in said {
            printed.push_str(&line);
            printed.push('\n');
        }
        assert!(printed == text(&one[2]));
        assert!(missed as i128 == whole(&one[3]));
    }
    let only_sound = [Ended { title: String::from("a"), faulty: false, refused: false, why: String::new() }];
    assert!(lines("x", &only_sound).is_err());
}
