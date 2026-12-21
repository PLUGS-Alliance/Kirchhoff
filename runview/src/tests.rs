use crate::bundle::{base_of, headroom, put_figures, verdicts};
use crate::score::{composite, Stage};

fn stage(stage: i64, s: f64, w: f64) -> Stage {
    Stage { stage: stage, s: s, w: w }
}

#[test]
fn a_failed_gate_caps_the_score_at_one_half() {
    let stages = vec![stage(1, 1.0, 3.0), stage(2, 1.0, 1.0)];
    let held = composite(&stages, true);
    let failed = composite(&stages, false);
    assert!(held.score == 1.0);
    assert!(failed.score == 0.5);
    assert!(failed.held == 1.0);
}

#[test]
fn q_is_the_weighted_mean_and_points_add_up() {
    let stages = vec![stage(1, 1.0, 3.0), stage(2, 0.0, 1.0)];
    let c = composite(&stages, true);
    assert!((c.q - 0.75).abs() < 1e-12);
    let mut lost = 0.0;
    for r in &c.rows {
        lost += r.points;
    }
    assert!((1.0 - c.score - lost).abs() < 1e-12);
}

#[test]
fn a_stage_score_is_held_between_0_and_1() {
    let stages = vec![stage(1, 1.14, 1.0), stage(2, -0.2, 1.0), stage(3, f64::NAN, 1.0)];
    let c = composite(&stages, true);
    assert!((c.q - 1.0 / 3.0).abs() < 1e-12);
    assert!(c.score <= 1.0);
}

#[test]
fn no_weight_gives_q_of_0() {
    let c = composite(&vec![stage(1, 1.0, 0.0)], true);
    assert!(c.q == 0.0);
    assert!(c.score == 0.5);
}

#[test]
fn headroom_reads_the_sense() {
    assert!(headroom(Some(76.0), Some(160.0), "at most") == Some(0.525));
    assert!(headroom(Some(305.0), Some(300.0), "at least").map(|x| (x - 1.0 / 60.0).abs() < 1e-12) == Some(true));
    assert!(headroom(Some(1.0), Some(0.0), "at most").is_none());
    assert!(headroom(Some(1.0), Some(2.0), "equals").is_none());
}

#[test]
fn a_station_id_finds_its_station_and_profile() {
    let known = vec![String::from("trip"), String::from("firmware"), String::from("firmware-settings")];
    let profiles = vec![String::from("hydro-one"), String::from("bc-hydro")];
    let (b, p) = base_of("trip-deep-short-hydro-one", &known, &profiles);
    assert!(b == "trip" && p == "hydro-one");
    let (b, p) = base_of("firmware-settings", &known, &profiles);
    assert!(b == "firmware-settings" && p.is_empty());
    let (b, p) = base_of("noise", &known, &profiles);
    assert!(b.is_empty() && p.is_empty());
}

#[test]
fn verdicts_take_the_line_after_each_name() {
    let v = verdicts("== schematic\nschematic: PASS. 131 parts\n== trip\nFAIL: it ran on\n  more\n");
    assert!(v.len() == 2);
    assert!(v[0].0 == "schematic" && v[0].1 == "pass");
    assert!(v[1].1 == "fail" && v[1].2 == "FAIL: it ran on");
}

#[test]
fn a_trace_keeps_its_window_and_its_last_row() {
    let mut csv = String::from("ms,volts\n");
    let mut i = 0;
    while i < 100 {
        csv.push_str(&format!("{},{}\n", i, i * 2));
        i += 1;
    }
    let tr = crate::trace::cut(&csv, 10.0, 60.0, 10);
    assert!(tr.all_rows == 100);
    assert!(tr.in_window == 51);
    assert!(tr.rows[0][0] == 10.0);
    assert!(tr.rows[tr.rows.len() - 1][0] == 60.0);
    assert!(tr.rows.len() <= 11);
}

#[test]
fn a_page_with_a_hole_missing_is_refused() {
    let parts = crate::page::Parts { template: "{{style}}{{code}}{{title}}", style: "", code: "", font_base64: "", title: "x" };
    assert!(crate::page::fill(&parts, "{}").is_err());
}

#[test]
fn the_bundle_never_ends_its_script() {
    let style = "a{{font}}";
    let parts = crate::page::Parts {
        template: "<style>{{style}}</style><script>{{code}}</script><title>{{title}}</title><script type=\"application/json\">{{bundle}}</script>",
        style: style,
        code: "",
        font_base64: "AA",
        title: "<b>",
    };
    let page = crate::page::fill(&parts, "{\"x\":\"</script><script>alert(1)</script>\"}").unwrap();
    assert!(page.contains("\\u003c/script>"));
    assert!(page.contains("&lt;b&gt;"));
    assert!(page.matches("</script>").count() == 2);
}

#[test]
fn a_turned_part_swaps_its_sides() {
    let log = "{\"tool\":\"new_board\",\"args\":{\"name\":\"b\",\"width\":10,\"height\":5}}\n{\"tool\":\"define_footprint\",\"args\":{\"name\":\"F\",\"body\":{\"x0\":-2,\"y0\":-1,\"x1\":2,\"y1\":1}}}\n{\"tool\":\"add_part\",\"args\":{\"name\":\"R1\",\"footprint\":\"F\"}}\n{\"tool\":\"place_part\",\"args\":{\"part\":\"R1\",\"x\":5,\"y\":2,\"turn\":90}}\nnot json\n";
    let b = crate::board::read(log);
    assert!(b.width == 10.0);
    assert!(b.parts.len() == 1);
    let p = &b.parts[0];
    assert!((p.x0 - 4.0).abs() < 1e-9 && (p.x1 - 6.0).abs() < 1e-9);
    assert!((p.y0 - 0.0).abs() < 1e-9 && (p.y1 - 4.0).abs() < 1e-9);
}

#[test]
fn a_sentence_takes_its_figures_from_the_device_file() {
    let device = match pyjson::loads(r#"{"panel": {"best_voltage": ["31.81 V", "K", "phono"]}, "n": 3, "parts": {"U2": {"value": "12 V"}}}"#) {
        Ok(v) => v,
        Err(_) => pyjson::Value::Null,
    };
    assert!(put_figures("at about {panel.best_voltage}.", &device) == "at about 31.81 V.");
    assert!(put_figures("{n} of {nothing.here}", &device) == "3 of {nothing.here}");
    assert!(put_figures("an open {brace", &device) == "an open {brace");
    assert!(put_figures("U2 makes {U2.value}", &device) == "U2 makes 12 V");
}
