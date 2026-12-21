//! Python's own answers: `review/check.py`'s `main()` (Python 3.11.3) on small made-up scores and findings, with the
//! day fixed. `status` is the exit status, or `error` and the kind of exception that stopped it.

pub struct Case {
    pub kept: &'static str,
    pub record: Option<&'static str>,
    pub today: i64,
    pub printed: &'static str,
    pub status: &'static str,
}

pub const CASES: [Case; 9] = [
    Case {
        kept: r#"[["results/bench/a.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}], ["results/stages/s.jsonl:3", {"kind": "score", "stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}, "specification": "row spec"}]]"#,
        record: Some(r#"{"reviews": [{"date": "2026-12-01"}, {"date": "2027-01-03"}, {"date": "2026-12-25"}], "findings": [{"id": "f1", "found": "2026-11-20", "fate": {"fate": "changed", "reason": "r", "version": "v2", "on": "2026-12-02"}}, {"id": "f2", "found": "2026-12-05", "fate": {"fate": "parked", "reason": "r", "look_again": "2027-W02-1"}}, {"id": "f3", "found": "2026-11-02", "fate": null, "proposed": {"fate": "dropped", "reason": "r"}}, {"id": "f4", "found": "2026-12-10", "proposed": {"fate": "parked", "reason": "r", "look_again": "soon"}}, {"id": "f5", "found": "2026-12-11", "proposed": {"fate": "changed", "reason": ""}}, {"id": "f6", "found": "2026-12-12", "proposed": {"fate": "changed", "reason": "x"}, "regression": true}, {"id": "f7", "found": "2026-10-01", "proposed": {"fate": "maybe"}}, {"id": "f8", "found": "2026-12-20", "fate": {"fate": "dropped", "reason": "r", "on": "2026-11-30"}}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 2 of 2 scores name the Specification revision and the rest
    graded against: row spec
    graded against: spec rev 0

Gate 2, a fate for each finding: 3 decided, 5 waiting for a review, 8 in all
    f4: parked, with no date to look again
    f5: no reason
    f6: changed, with no version
    f7: no fate
    reviews held: 1; next: 2026-12-25

Measures, diagnostics only
    median age of the findings that wait: 11 days
    proposed fates of the waiting: 2 changed, 1 parked, 1 dropped
    closed in this pass against opened: 1 against 5
    regressions, a right verdict turned wrong: 1

FAIL: 4 findings without a well-formed fate or proposal; 2 findings older than the last review with no fate: f3, f7
"#,
        status: "1",
    },
    Case {
        kept: r#"[["results/bench/b00.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b01.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "weights": "w", "id": "i"}}], ["results/bench/b02.json", {"stamp": {"specification": "spec rev 0", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}], ["results/bench/b03.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "id": "i"}}], ["results/bench/b04.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "pool": "p", "weights": "w", "id": "i"}}], ["results/bench/b05.json", {"stamp": {"tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}], ["results/bench/b06.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b07.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b08.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b09.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b10.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["results/bench/b11.json", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w"}}], ["x", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": ""}}], ["y", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": 0}}], ["z", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": []}}], ["w", {}], ["v", {"stamp": null}], ["u", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "ok", "extra": null}}], ["t", {"specification": "\u00c4lter", "stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}], ["s", {"specification": "", "stamp": {"specification": "", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}], ["r", {"stamp": {"specification": "b", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"findings": []}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 3 of 21 scores name the Specification revision and the rest
    no full stamp: results/bench/b00.json
    no full stamp: results/bench/b01.json
    no full stamp: results/bench/b02.json
    no full stamp: results/bench/b03.json
    no full stamp: results/bench/b04.json
    no full stamp: results/bench/b05.json
    no full stamp: results/bench/b06.json
    no full stamp: results/bench/b07.json
    no full stamp: results/bench/b08.json
    no full stamp: results/bench/b09.json
    graded against: 
    graded against: b
    graded against: spec rev 0
    graded against: Älter

Gate 2, a fate for each finding: 0 decided, 0 waiting for a review, 0 in all
    reviews held: 0; next: none set

Measures, diagnostics only
    median age of the findings that wait: 0 days
    proposed fates of the waiting: 0 changed, 0 parked, 0 dropped
    closed in this pass against opened: 0 against 0
    regressions, a right verdict turned wrong: 0

FAIL: 18 scores without a full stamp
"#,
        status: "1",
    },
    Case {
        kept: r#"[]"#,
        record: Some(r#"{"findings": [{"id": "a", "found": "2026-12-18"}, {"id": "b", "found": "2026-12-21"}, {"id": "c", "found": "2026-12-01", "proposed": {}}, {"id": "d", "found": "20261219", "proposed": {"fate": "dropped", "reason": "r"}}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 0 of 0 scores name the Specification revision and the rest

Gate 2, a fate for each finding: 0 decided, 4 waiting for a review, 4 in all
    a: no fate
    b: no fate
    c: no fate
    reviews held: 0; next: none set

Measures, diagnostics only
    median age of the findings that wait: 2.5 days
    proposed fates of the waiting: 0 changed, 0 parked, 1 dropped
    closed in this pass against opened: 0 against 4
    regressions, a right verdict turned wrong: 0

FAIL: 3 findings without a well-formed fate or proposal
"#,
        status: "1",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"reviews": [{"date": "2026-12-21"}], "findings": [{"id": "a", "found": "2026-12-20", "proposed": {"fate": "dropped", "reason": "r"}}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0

Gate 2, a fate for each finding: 0 decided, 1 waiting for a review, 1 in all
    reviews held: 1; next: none set

Measures, diagnostics only
    median age of the findings that wait: 1 days
    proposed fates of the waiting: 0 changed, 0 parked, 1 dropped
    closed in this pass against opened: 0 against 0
    regressions, a right verdict turned wrong: 0

FAIL: 1 findings older than the last review with no fate: a
"#,
        status: "1",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"findings": [{"id": "a", "found": "2026-12-20", "proposed": {"fate": "parked", "reason": "r", "look_again": null}}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0
"#,
        status: "error TypeError",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"reviews": [{"date": "2026-12-15"}], "findings": [{"id": 5, "found": "2026-12-01"}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0

Gate 2, a fate for each finding: 0 decided, 1 waiting for a review, 1 in all
    5: no fate
"#,
        status: "error TypeError",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: None,
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0
"#,
        status: "error FileNotFoundError",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"findings": [}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0
"#,
        status: "error JSONDecodeError",
    },
    Case {
        kept: r#"[["a", {"stamp": {"specification": "spec rev 0", "tests": "t", "bench": "b", "pool": "p", "weights": "w", "id": "i"}}]]"#,
        record: Some(r#"{"reviews": [{"date": "2026-12-15"}], "findings": [{"id": "a", "found": "2026-12-16", "fate": {"fate": "dropped", "reason": "r", "on": null}}]}"#),
        today: 20808,
        printed: r#"Gate 1, the stamp: 1 of 1 scores name the Specification revision and the rest
    graded against: spec rev 0

Gate 2, a fate for each finding: 1 decided, 0 waiting for a review, 1 in all
    reviews held: 1; next: none set

Measures, diagnostics only
    median age of the findings that wait: 0 days
    proposed fates of the waiting: 0 changed, 0 parked, 0 dropped
"#,
        status: "error TypeError",
    },
];
