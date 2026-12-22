use crate::any;
use crate::build;
use crate::judge;
use crate::kit;
use crate::market::Market;
use crate::partner;
use crate::serve;
use place::value::{parse, Value};

fn json(text: &str) -> Value {
    match parse(text) {
        Ok(v) => v,
        Err(e) => panic!("{}", e),
    }
}

/// A small world of its own, so that a change of a fact file does not move the tests.
fn world(late: &str, short: &str, wrong: &str) -> Value {
    json(&format!(r#"{{"sellers": {{"shop": {{"name": "Shop", "ships": 1, "transit": 2, "shipping_usd": 10.0}}, "far": {{"name": "Far", "ships": 2, "transit": 5, "shipping_usd": 20.0}}}},
      "offers": [
       {{"item": "lid", "state": "loose", "seller": "shop", "usd": 1.0, "falls": "flat", "factory_days": 5, "moq": 1, "what": "a lid"}},
       {{"item": "lid", "state": "seated", "seller": "shop", "usd": 2.0, "falls": "flat", "factory_days": 7, "moq": 1, "what": "a lid"}},
       {{"item": "screw", "state": "loose", "seller": "far", "usd": 0.5, "falls": "steep", "factory_days": 0, "moq": 10, "what": "a screw"}}],
      "quote_days": {{"value": 7}}, "before": {{"seated": "loose"}},
      "trouble": {{"late": {{"value": {late}}}, "late_days": {{"values": [2, 2]}}, "slow": {{"value": 0.0}}, "slow_days": {{"values": [3, 3]}},
       "short": {{"value": {short}}}, "wrong_state": {{"value": {wrong}}}, "no_record": {{"value": 0.0}}}}}}"#))
}

fn supply() -> Value {
    json(r#"{"slope": {"values": {"flat": 0.0, "steep": 0.5}}, "tiers": {"values": [1, 10, 100, 1000]}}"#)
}

fn ask(m: &mut Market, tool: &str, args: &str) -> Result<Value, String> {
    m.call(tool, &json(args)).map(|v| v.at("answer").clone())
}

fn good(m: &mut Market, tool: &str, args: &str) -> Value {
    match ask(m, tool, args) {
        Ok(v) => v,
        Err(e) => panic!("{}", e),
    }
}

fn refused(m: &mut Market, tool: &str, args: &str, says: &str) {
    match ask(m, tool, args) {
        Ok(_) => panic!("{} was let through", tool),
        Err(e) => assert!(e.contains(says)),
    }
}

const TWO: &str = r#"{"lines": [{"item": "lid", "state": "seated", "count": 5}, {"item": "screw", "state": "loose", "count": 40}], "need_by_day": 9}"#;

#[test]
fn a_quote_adds_up() {
    let mut m = Market::new(world("0.0", "0.0", "0.0"), supply(), 1);
    let q = good(&mut m, "quote", TWO);
    // 5 lids at 2.00, 40 screws at 0.50 x (1000 / 10)^0.5 = 5.00, and two parcels at 10.00 and 20.00.
    assert!(q.at("total_cents").int() == 1000 + 20000 + 3000);
    // The lid: 7 days to make, 1 to ship, 2 on the road. The screws: 0, 2 and 5.
    assert!(q.at("complete_day").int() == 10);
    assert!(!q.at("in_time").truth());
    assert!(q.at("days_to_spare").int() == -1);
}

#[test]
fn refusals_name_the_way_out() {
    let mut m = Market::new(world("0.0", "0.0", "0.0"), supply(), 1);
    refused(&mut m, "quote", r#"{"lines": [{"item": "lid", "state": "welded", "count": 5}]}"#, "it is offered as: loose, seated");
    refused(&mut m, "quote", r#"{"lines": [{"item": "screw", "state": "loose", "count": 8}]}"#, "comes in 10 or more");
    refused(&mut m, "quote", r#"{"lines": []}"#, "give lines");
    good(&mut m, "quote", TWO);
    refused(&mut m, "order", r#"{"quote": "Q1", "ceiling_cents": 99999}"#, "approved_by");
    refused(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 23999}"#, "over the ceiling");
    refused(&mut m, "order", r#"{"quote": "Q9", "approved_by": "A person", "ceiling_cents": 99999}"#, "no quote Q9");
    assert!(m.orders.len() == 0);
    good(&mut m, "advance", r#"{"days": 8}"#);
    refused(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 99999}"#, "ran out");
}

#[test]
fn an_order_arrives_when_it_was_promised() {
    let mut m = Market::new(world("0.0", "0.0", "0.0"), supply(), 1);
    good(&mut m, "quote", TWO);
    good(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 24000}"#);
    refused(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 24000}"#, "ordered already");
    refused(&mut m, "receive", r#"{"order": "O1"}"#, "no parcel");
    good(&mut m, "advance", r#"{"days": 7}"#);
    let first = good(&mut m, "receive", r#"{"order": "O1"}"#);
    assert!(first.at("lines").list().len() == 1 && first.at("parcels_still_to_come").int() == 1);
    good(&mut m, "advance", r#"{"days": 3}"#);
    let second = good(&mut m, "receive", r#"{"order": "O1"}"#);
    assert!(second.at("all_as_ordered").truth() && second.at("parcels_still_to_come").int() == 0);
}

#[test]
fn a_late_parcel_is_told_on_its_day_and_not_before() {
    let mut m = Market::new(world("1.0", "0.0", "0.0"), supply(), 1);
    good(&mut m, "quote", r#"{"lines": [{"item": "lid", "state": "seated", "count": 5}]}"#);
    good(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 99999}"#);
    good(&mut m, "advance", r#"{"days": 9}"#);
    let before = good(&mut m, "status", r#"{"order": "O1"}"#);
    assert!(before.at("parcels").list()[0].at("expected_day").int() == 10);
    good(&mut m, "advance", r#"{"days": 1}"#);
    let after = good(&mut m, "status", r#"{"order": "O1"}"#);
    assert!(after.at("parcels").list()[0].at("expected_day").int() == 12);
}

#[test]
fn a_wrong_state_is_found_and_made_good() {
    let mut m = Market::new(world("0.0", "0.0", "1.0"), supply(), 1);
    good(&mut m, "quote", r#"{"lines": [{"item": "lid", "state": "seated", "count": 5}]}"#);
    good(&mut m, "order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 99999}"#);
    good(&mut m, "advance", r#"{"days": 10}"#);
    let got = good(&mut m, "receive", r#"{"order": "O1"}"#);
    let line = &got.at("lines").list()[0];
    assert!(!line.at("as_ordered").truth() && line.at("came").int() == 5 && line.at("in_state").int() == 4);
    let again = good(&mut m, "replace", r#"{"order": "O1", "item": "lid"}"#);
    assert!(again.at("count").int() == 1 && again.at("promised_day").int() == 20);
    refused(&mut m, "replace", r#"{"order": "O1", "item": "lid"}"#, "made good already");
}

#[test]
fn a_log_gives_the_same_market_again() {
    let mut log = String::new();
    let mut a = Market::new(world("0.5", "0.5", "0.5"), supply(), 9);
    for (tool, args) in [("quote", TWO), ("order", r#"{"quote": "Q1", "approved_by": "A person", "ceiling_cents": 99999}"#), ("advance", r#"{"days": 30}"#), ("status", r#"{"order": "O1"}"#), ("receive", r#"{"order": "O1"}"#)] {
        let (_, refused, line) = serve::said(&mut a, tool, &json(args));
        assert!(!refused);
        if let Some(line) = line {
            log.push_str(&line);
        }
    }
    let mut b = Market::new(world("0.5", "0.5", "0.5"), supply(), 9);
    // A question is not kept: four lines of five calls.
    assert!(serve::replay(&mut b, &log) == Ok(4));
    let ask = r#"{"order": "O1"}"#;
    assert!(good(&mut a, "status", ask).dumps(false, false) == good(&mut b, "status", ask).dumps(false, false));
    assert!(serve::replay(&mut b, &log).is_err());
}

#[test]
fn the_protocol_answers() {
    let mut m = Market::new(world("0.0", "0.0", "0.0"), supply(), 1);
    let (hello, _) = serve::respond(&mut m, r#"{"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}"#);
    assert!(hello.map(|t| t.contains("kit-market")) == Some(true));
    let (quiet, _) = serve::respond(&mut m, r#"{"jsonrpc": "2.0", "method": "notifications/initialized"}"#);
    assert!(quiet.is_none());
    let (list, _) = serve::respond(&mut m, r#"{"jsonrpc": "2.0", "id": 2, "method": "tools/list"}"#);
    let list = json(&list.unwrap());
    assert!(list.at("result").at("tools").list().len() == 7);
    let (bad, kept) = serve::respond(&mut m, r#"{"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "order", "arguments": {"quote": "Q1"}}}"#);
    assert!(json(&bad.unwrap()).at("result").at("isError").truth() && kept.is_none());
}

fn row(lid: &str, off: &str, up: &str, screw: &str) -> Value {
    let mut screws = Vec::new();
    for _ in 0..8 {
        screws.push(screw);
    }
    json(&format!(r#"{{"arm": "a", "way": "none", "asked": "full", "mm": 0.5, "seed": 1, "lid": "{lid}", "end": {{"corners_mm": [[{off}, 0.0, {up}], [0.0, 0.0, 0.0]]}}, "screws": [{}]}}"#, screws.join(",")))
}

/// Each planted fault is refused, and a good unit passes.
#[test]
fn the_judge_refuses_each_fault() {
    let bars = judge::Bars { gasket: 0.5, closed: 0.05, head: 0.1, torque: vec![1.0, 1.4], turns: vec![5.0, 7.5], screws: 8 };
    let fine = r#"{"started": true, "why": "", "torque_nm": 1.2, "turns": 5.7, "head_off_lid_mm": 0.0}"#;
    assert!(judge::fault(&row("placed", "0.3", "0.01", fine), &bars).is_none());
    assert!(judge::fault(&row("stopped high", "0.0", "0.0", fine), &bars).is_some());
    assert!(judge::fault(&row("dropped", "0.0", "0.0", fine), &bars).is_some());
    assert!(judge::fault(&row("placed", "-0.6", "0.0", fine), &bars).is_some());
    assert!(judge::fault(&row("placed", "0.0", "0.2", fine), &bars).is_some());
    for bad in [r#"{"started": false, "why": "stands on the lid", "torque_nm": 0.0, "turns": 0.0, "head_off_lid_mm": null}"#,
        r#"{"started": true, "why": "", "torque_nm": 0.6, "turns": 5.7, "head_off_lid_mm": 0.0}"#,
        r#"{"started": true, "why": "", "torque_nm": 1.2, "turns": 2.0, "head_off_lid_mm": 0.0}"#,
        r#"{"started": true, "why": "", "torque_nm": 1.2, "turns": 5.7, "head_off_lid_mm": 0.9}"#] {
        assert!(judge::fault(&row("placed", "0.0", "0.0", bad), &bars).is_some());
    }
}

#[test]
fn a_cause_is_found_by_the_other_way() {
    let bars = judge::Bars { gasket: 0.5, closed: 0.05, head: 0.1, torque: vec![1.0, 1.4], turns: vec![5.0, 7.5], screws: 8 };
    let one = |way: &str, off: &str, mm: &str| json(&format!(r#"{{"arm": "a", "way": "{way}", "asked": "lid", "mm": {mm}, "seed": 1, "lid": "placed", "end": {{"corners_mm": [[{off}, 0.0, 0.6]]}}, "screws": []}}"#));
    let t = judge::table(&vec![one("none", "0.9", "1.0"), one("nest", "0.1", "1.0"), one("none", "3.0", "3.0"), one("nest", "3.0", "3.0"), one("none", "0.9", "0.0")], &bars);
    assert!(t[0].cause().starts_with("the design or the nest"));
    assert!(t[1].cause() == "");
    assert!(t[2].cause().starts_with("the arm or the cell"));
    assert!(t[4].cause().starts_with("the design: it fails"));
    let short = json(r#"{"arm": "s", "way": "none", "asked": "lid", "mm": 0.0, "seed": 0, "broke": "RuntimeError: the arm does not start where the plan does: 31.1 mm away"}"#);
    assert!(judge::table(&vec![short], &bars)[0].cause().starts_with("the arm: it is too short"));
    // two arms, one guide, a perfect cell: what one arm does, the design allows
    let two = |arm: &str, off: &str| json(&format!(r#"{{"arm": "{arm}", "way": "nest", "asked": "lid", "mm": 0.0, "seed": 1, "lid": "placed", "end": {{"corners_mm": [[{off}, 0.0, 0.0]]}}, "screws": []}}"#));
    let t = judge::table(&vec![two("stiff", "0.1"), two("soft", "0.9")], &bars);
    assert!(t[1].cause().starts_with("the arm: another arm passes"));
    let t = judge::table(&vec![two("stiff", "0.9"), two("soft", "0.9")], &bars);
    assert!(t[0].cause().starts_with("the design: it fails in a perfect cell") && t[1].cause().starts_with("the design"));
}

#[test]
fn the_bill_is_read_once_a_row() {
    let items = kit::bill_items("item,count\n\"box base\",1,\"a shop\"\n\"cord\",1,\"x\"\n\"cord\",1,\"y\"\n");
    assert!(items.len() == 2 && items[0] == "box base" && items[1] == "cord");
}

#[test]
fn a_pedestal_s_gap_is_measured_in_plan() {
    let solids = json(r#"{"lid": {"prisms": [{"what": "a pedestal", "x": [10, 20], "y": [0, 10], "z": [5, 49]}]},
      "parts": [{"part": "near", "x": [20.8, 30], "y": [0, 10], "z": [7, 40]}, {"part": "low", "x": [20.1, 30], "y": [0, 10], "z": [1, 4]}, {"part": "under", "x": [10, 20], "y": [0, 10], "z": [1, 4]}]}"#);
    let (gap, part, high) = kit::tightest(&solids);
    assert!((gap - 0.8).abs() < 1e-9 && part == "near" && high == 35.0);
    assert!(kit::guide_from(&solids, 1.0) == 35.0 && kit::guide_from(&solids, 0.5) == 0.0);
}

#[test]
fn a_revision_becomes_an_order() {
    let kit = json(r#"{"lines": [{"revisions": ["A"], "item": "lid", "state": "seated", "count": 1}, {"revisions": ["A", "B"], "item": "screw", "state": "loose", "count": 3}, {"revisions": ["B"], "item": "lid", "state": "loose", "count": 1}]}"#);
    let lines = kit::order_lines(&kit, &world("0.0", "0.0", "0.0"), "A", 2);
    let rows = lines.at("lines").list();
    // Two lids, and ten screws: six are wanted, and the seller's least is ten.
    assert!(rows.len() == 2 && rows[0].at("count").int() == 2 && rows[1].at("count").int() == 10);
    let mut m = Market::new(world("0.0", "0.0", "0.0"), supply(), 1);
    assert!(m.call("quote", &lines).is_ok());
}

#[test]
fn opening_first_trades_hands_for_freight() {
    let rows = vec![json(r#"{"what": "step 1: unplug", "value": 20}"#), json(r#"{"what": "step 2: wait five minutes", "value": 300}"#), json(r#"{"what": "step 3: undo", "value": 340}"#),
        json(r#"{"what": "grams to aluminium extrusion scrap", "value": 1000.0}"#), json(r#"{"what": "grams to board", "value": 500.0}"#), json(r#"{"what": "a share", "value": 0.5}"#)];
    let world = json(r#"{"wait_step": "wait", "ways": [{"id": "whole", "name": "w", "last_step_here": 1, "kept": []}, {"id": "opened", "name": "o", "last_step_here": 3, "kept": ["aluminium extrusion scrap"]}],
      "money": {"freight": {"values": [1.0, 2.0]}, "aluminium": {"values": [1.0, 2.0]}, "cable": {"values": [0.0, 0.0]}, "hands": {"values": [10.0, 40.0]}}}"#);
    let (steps, streams) = partner::steps(&rows);
    assert!(steps.len() == 3 && streams.len() == 2);
    let ways = partner::ways(&world, &steps, &streams).unwrap();
    assert!(ways[0].hands_s == 20.0 && ways[0].sent_g == 1500.0 && ways[1].hands_s == 360.0 && ways[1].wait_s == 300.0 && ways[1].sent_g == 500.0);
    // Sent whole, it saves nothing against itself.
    assert!(partner::saves(&world, &ways[0], &ways[0], &streams) == (0.0, 0.0));
    // 340 s more of hands. At worst: 1 kg x 1 + 1 kg x 1 - 340 / 3600 x 40; at best: 2 + 2 - 340 / 3600 x 10.
    let (low, high) = partner::saves(&world, &ways[0], &ways[1], &streams);
    assert!((low - (2.0 - 340.0 / 90.0)).abs() < 1e-9 && (high - (4.0 - 340.0 / 360.0)).abs() < 1e-9);
}

// ---- the second round's judge

fn build_limits() -> build::Limits {
    let cell = json(r#"{"judge": {"gasket": {"value": 0.5}, "closed": {"value": 0.05}, "head": {"value": 0.1}, "torque": {"values": [1.0, 1.4]}, "turns": {"values": [5.0, 7.5]}}}"#);
    let build = json(r#"{"judge": {"board": {"values": [0.4, 0.4]}, "plug": {"value": 0.5}, "wire_bend": {"value": 6.0}, "sink": {"value": 0.5}, "pads": {"value": 0.9}}}"#);
    build::limits(&cell, &build)
}

fn lid_screws(turns: f64, off: f64) -> String {
    let mut all = Vec::new();
    for k in 1..9 {
        all.push(format!(r#"{{"screw": {}, "started": true, "why": "", "torque_nm": 1.2, "turns": {}, "head_off_mm": 0.01}}"#, k, if k == 5 { turns } else { 5.8 }));
    }
    format!(r#"{{"step": "lid screws in", "did": "", "why": "", "seconds": 40.0, "screws": [{}], "corners_mm": [[{}, 0.0, 0.0], [0.0, 0.0, 0.01]]}}"#, all.join(","), off)
}

fn said(text: &str) -> build::Said {
    build::step(&json(text), &build_limits())
}

#[test]
fn a_step_is_done_failed_or_left() {
    let good = said(r#"{"step": "board in", "did": "", "why": "", "corners_mm": [[0.1, 0.1, 0.0], [0.2, 0.0, 0.03]]}"#);
    assert!(good.did == build::Did::Done);
    let high = said(r#"{"step": "board in", "did": "", "why": "", "corners_mm": [[0.1, 0.1, 6.0], [0.2, 0.0, 6.0]]}"#);
    assert!(high.did == build::Did::Failed && high.why.contains("not down on its bosses") && !high.hidden);
    let left = said(r#"{"step": "lid on", "did": "not attempted", "why": "it needs the step before it: board in"}"#);
    assert!(left.did == build::Did::Left && left.why.contains("board in"));
}

#[test]
fn what_looks_done_and_is_not_is_counted() {
    let half = said(r#"{"step": "plug J1", "did": "", "why": "", "out_mm": 3.1, "across_mm": [0.1, 0.0], "bend_mm": 8.0}"#);
    assert!(half.did == build::Did::Failed && half.hidden && half.why == "the plug is half in");
    let beside = said(r#"{"step": "plug J1", "did": "", "why": "", "out_mm": 3.1, "across_mm": [-13.0, 0.0], "bend_mm": 8.0}"#);
    assert!(beside.did == build::Did::Failed && !beside.hidden);
    let bent = said(r#"{"step": "plug J2", "did": "", "why": "", "out_mm": 0.1, "across_mm": [0.1, 0.0], "bend_mm": 4.0}"#);
    assert!(bent.did == build::Did::Failed && bent.hidden);
    let under = said(r#"{"step": "lid on", "did": "", "why": "", "wire_over_rim": true}"#);
    assert!(under.did == build::Did::Failed && under.hidden);
}

#[test]
fn the_lids_screws_are_judged_as_in_the_first_round() {
    assert!(said(&lid_screws(5.8, 0.1)).did == build::Did::Done);
    let crossed = said(&lid_screws(3.0, 0.1));
    assert!(crossed.did == build::Did::Failed && crossed.hidden && crossed.why.contains("wrong depth"));
    let gasket = said(&lid_screws(5.8, 0.7));
    assert!(gasket.did == build::Did::Failed && gasket.hidden && gasket.why.contains("gasket"));
}

fn trial_row(arm: &str, sense: &str, up: f64, deep: f64) -> Value {
    json(&format!(r#"{{"rev": "B", "arm": "{}", "sense": "{}", "mm": 1.0, "seed": 3, "deepest_mm": {}, "teardown": [],
      "build": [{{"step": "board in", "did": "", "why": "", "seconds": 8.0, "corners_mm": [[0.0, 0.0, {}]]}}]}}"#, arm, sense, deep, up))
}

#[test]
fn the_cause_is_found_by_experiment() {
    let l = build_limits();
    let t = build::table(&vec![trial_row("ur5e", "blind", 6.0, 0.1), trial_row("ur5e", "touch", 0.0, 0.1)], &l);
    assert!(t.len() == 2 && t[0].done == 0 && t[1].done == 1);
    assert!(t[0].cause().contains("the plan"));
    let t = build::table(&vec![trial_row("yam", "touch", 6.0, 0.1), trial_row("ur5e", "touch", 0.0, 0.1)], &l);
    assert!(t[0].cause().contains("the arm"));
    let t = build::table(&vec![trial_row("ur5e", "touch", 6.0, 0.1)], &l);
    assert!(t[0].cause().contains("the design or the cell"));
}

#[test]
fn a_run_whose_solids_sank_counts_for_nothing() {
    let l = build_limits();
    assert!(build::table(&vec![trial_row("ur5e", "touch", 0.0, 0.9)], &l).len() == 0);
    assert!(!build::sound(&json(r#"{"broke": "ValueError"}"#), &l));
}

#[test]
fn shares_of_the_times() {
    let list = vec![5.0, 1.0, 3.0, 2.0, 4.0];
    assert!(build::share(&list, 0.5) == 3.0 && build::share(&list, 0.0) == 1.0 && build::share(&list, 1.0) == 5.0);
}

#[test]
fn the_hand_over_counts_two_plugs_as_one_step() {
    let facts = json(r#"{"seen_by": {"values": {"the plug is half in": "its height"}}, "earth": {"values": {"B": "not simulated"}}, "revisions": {"values": {}}, "handover": {"value": "about"}}"#);
    let r = json(r#"{"rev": "B", "arm": "ur5e", "sense": "touch", "mm": 1.0, "seed": 3, "deepest_mm": 0.1, "teardown": [],
      "build": [{"step": "plug J1", "did": "", "why": "", "seconds": 4.0, "out_mm": 0.1, "across_mm": [0.1, 0.0], "bend_mm": 8.0},
                {"step": "plug J2", "did": "", "why": "", "seconds": 5.0, "out_mm": 3.1, "across_mm": [0.1, 0.0], "bend_mm": 8.0},
                {"step": "lid on", "did": "not attempted", "why": "it needs the step before it: plug J2", "seconds": 0.0}]}"#);
    let out = build::handover(&vec![r], &build_limits(), &facts, &json(r#"{"cells": [
      {"arm": "ur5e", "asked": "lid", "way": "none", "mm": 1.0, "tried": 12, "passed": 0, "why": "the lid stopped high: a pedestal stands on a part (5); the gasket lies on the hard stop (7)"},
      {"arm": "ur5e", "asked": "lid", "way": "nest", "mm": 1.0, "tried": 12, "passed": 12, "why": ""}]}"#));
    let steps = out.at("steps").list();
    let quiet = steps[2].at("looks_done_but_is_not").list();
    assert!(steps[2].at("guide").text() == "none" && steps[2].at("tried").int() == 12 && quiet.len() == 1 && quiet[0].at("count").int() == 7);
    assert!(steps.len() == 4 && steps[0].at("step").text() == "leads-plugged");
    assert!(steps[0].at("tried").int() == 1 && steps[0].at("done").int() == 0 && steps[0].at("seconds").at("median").num() == 9.0);
    assert!(steps[0].at("looks_done_but_is_not").list()[0].at("seen_by").text() == "its height");
    assert!(steps[1].at("tried").int() == 0 && steps[1].at("not_attempted").int() == 1);
    assert!(steps[3].at("step").text() == "earth-bond-made" && steps[3].at("tried").int() == 0);
}

#[test]
fn a_closed_box_whose_pads_touch_nothing_is_counted() {
    let closed = |touch: &str, lid: &str| -> String {
        let step = lid_screws(5.8, 0.0);
        let step = step.strip_suffix("}").unwrap_or("");
        format!(r#"{{"rev": "B", "arm": "ur5e", "sense": "touch", "mm": 1.0, "seed": 0, "deepest_mm": 0.1, "teardown": [], "build": [{}, "pad_push_n": 80.0, "pads_touch": {}, "lid_pads": {}}}]}}"#, step, touch, lid)
    };
    let rows = vec![json(&closed("1.0", "[12, 12]")), json(&closed("0.0", "[12, 12]")), json(&closed("1.0", "[3, 12]"))];
    let got = build::pads(&rows, &build_limits());
    assert!(got.len() == 1 && got[0].closed == 3 && got[0].below == 2 && got[0].lid == 2 && got[0].both == 1);
}

#[test]
fn a_second_device_file_that_drifts_is_found() {
    let k = json(r#"{"devices": {"apart": ["name", "parts J1"], "same_nets": ["J1"]}}"#);
    let a = json(r#"{"name": "a", "parts": {"J1": {"type": "block", "pins": {"1": "PV"}}, "R1": {"value": "1 ohm"}}, "house": {"volts": "120 V"}}"#);
    let good = json(r#"{"name": "b", "parts": {"J1": {"type": "header", "pins": {"1": "PV"}}, "R1": {"value": "1 ohm"}}, "house": {"volts": "120 V"}}"#);
    let bad = json(r#"{"name": "b", "parts": {"J1": {"type": "header", "pins": {"1": "GND"}}, "R1": {"value": "2 ohm"}}}"#);
    for x in kit::same_circuit(&k, &a, &good) {
        assert!(x.holds);
    }
    let got = kit::same_circuit(&k, &a, &bad);
    assert!(!got[0].holds && got[0].found == "parts R1, house" && got[1].holds && !got[2].holds);
}

// ---------------------------------------------------------------- any robot

fn lid_on(off: f64) -> Value {
    json(&format!(r#"{{"step": "lid on", "what": "mm", "size": 1.0, "seed": 0, "went_on": true, "note": {{"step": "lid on", "did": "", "why": "", "wire_over_rim": false, "corners_mm": [[{off}, 0.0, 0.6], [0.0, 0.1, 0.6]]}}}}"#))
}

#[test]
fn a_lid_that_is_off_its_place_does_not_pass_by_itself() {
    let l = build_limits();
    assert!(any::alone(&lid_on(0.2), &l).is_none());
    assert!(any::alone(&lid_on(-0.7), &l).is_some());
}

#[test]
fn a_plug_that_is_half_in_does_not_pass_by_itself() {
    let l = build_limits();
    let row = |out: f64| json(&format!(r#"{{"step": "plug J1", "what": "mm", "size": 1.0, "seed": 0, "went_on": true, "note": {{"step": "plug J1", "did": "", "why": "", "out_mm": {out}, "across_mm": [0.1, 0.1], "bend_mm": 6.3}}}}"#));
    assert!(any::alone(&row(0.2), &l).is_none());
    assert!(any::alone(&row(3.0), &l).is_some());
    assert!(any::alone(&json(r#"{"step": "plug J1", "broke": "x"}"#), &l).is_some());
}

#[test]
fn a_step_holds_only_up_to_its_first_failure() {
    let mut rows = Vec::new();
    for (size, off) in [(0.2, 0.0), (0.5, 0.0), (1.0, 0.9), (2.0, 0.0)] {
        let mut r = lid_on(off);
        r.set("size", place::value::f(size));
        rows.push(r);
    }
    let l = build_limits();
    let said = any::stands(&rows, &|r: &Value| any::alone(r, &l), "step");
    assert!(said.len() == 1);
    assert!(said[0].holds_to() == Some(0.5));
    assert!(said[0].fails_at() == Some(1.0));
}

#[test]
fn a_softness_goes_from_stiff_to_soft() {
    let mut rows = Vec::new();
    for (size, off) in [(2000.0, 0.9), (50000.0, 0.0), (10000.0, 0.1)] {
        let mut r = lid_on(off);
        r.set("size", place::value::f(size));
        r.set("what", place::value::s("soft"));
        rows.push(r);
    }
    let l = build_limits();
    let said = any::stands(&rows, &|r: &Value| any::alone(r, &l), "step");
    assert!(said[0].holds_to() == Some(10000.0));
}

#[test]
fn the_steps_with_two_hands_fail_for_the_reason_that_was_planted() {
    let p = any::PairBars { strip: 7.0, pull: 50.0, well: 2.0, slip: 1.0, opening: 2.0, ring: 2.15, nut: 2.1, socket: 3.6 };
    let row = |lead: f64, bit: f64, slip: f64, pull: f64| json(&format!(r#"{{"task": "lead", "lead_in_mm": {lead}, "bit_in_mm": {bit}, "held_in_mm": {lead}, "slip_mm": {slip}, "pull_n": {pull}, "out_mm": 2.0}}"#));
    let why = |r: Value| any::pair(&r, &p).unwrap_or(String::from("none"));
    assert!(why(row(7.0, 2.0, 0.02, 50.1)) == "none");
    // a hand softer than the pull that was asked for moves instead: the lead held, and that passes
    assert!(why(row(7.0, 2.0, 0.08, 44.0)) == "none");
    assert!(why(row(3.0, 2.0, 0.0, 50.1)).contains("does not go into"));
    let mut beside = row(7.0, 2.0, 0.02, 50.1);
    beside.set("lead_aside_mm", place::value::f(4.6));
    assert!(why(beside).contains("does not go into"));
    assert!(why(row(7.0, 0.5, 0.0, 50.1)).contains("does not find the terminal"));
    assert!(why(row(7.0, 2.0, 6.0, 3.0)).contains("pulls out"));
    assert!(why(json(r#"{"task": "ring", "on_mm": 0.4, "asked_mm": 4.0, "meets_mm": [-7.0, 0.1, 0.1]}"#)).contains("ring"));
    assert!(why(json(r#"{"task": "ring", "on_mm": 4.0, "asked_mm": 4.0, "meets_mm": [-7.0, 0.1, 0.1]}"#)) == "none");
    // it went past the stud, 14 mm beside it, and so just as far along it: this passed once
    assert!(why(json(r#"{"task": "ring", "on_mm": 7.8, "asked_mm": 4.0, "meets_mm": [-3.1, 13.9, -5.8]}"#)).contains("ring"));
    assert!(why(json(r#"{"task": "nut", "on_mm": 2.4, "asked_mm": 2.5, "meets_mm": [-7.0, 0.1, 0.1]}"#)) == "none");
}

#[test]
fn a_figure_that_nobody_has_read_never_counts_as_a_pass() {
    let robot = |joints: usize, repeat: &str| {
        let mut links = String::new();
        for k in 0..joints {
            links.push_str(if k > 0 { ", " } else { "" });
            links.push_str(r#"{"pos": [0.0, 0.0, 0.1], "torque": 10.0}"#);
        }
        json(&format!(r#"{{"hands": {{"right": {{"links": [{links}]}}}}, "figures": {{"repeatability_mm": {{"value": {repeat}}}}}}}"#))
    };
    let l = build_limits();
    let mut row = lid_on(0.0);
    row.set("size", place::value::f(0.5));
    let stands = any::stands(&vec![row], &|r: &Value| any::alone(r, &l), "step");
    let ask = |bend: f64, twist: f64| any::Need {
        step: String::from("unplug J2"),
        hand: String::from("right"),
        places: 1,
        low: Vec::new(),
        high: Vec::new(),
        push: 24.0,
        side: 20.0,
        twist,
        bend,
        seconds: 4.0,
        tool: String::from("grip"),
        moves: Vec::new(),
    };
    let with = |r: &Value, needs: &Vec<any::Need>, what: &str| {
        for (name, did, _) in any::paper(r, needs, &stands, 0.6) {
            if name == what {
                return any::word(did);
            }
        }
        "none"
    };
    let verdict = |r: &Value, what: &str| with(r, &Vec::new(), what);
    // with no needs worked out, any wrist was strong enough: this passed once
    assert!(verdict(&robot(7, "0.05"), "wrist torque") == "not known");
    assert!(with(&robot(7, "0.05"), &vec![ask(3.5, 0.2)], "wrist torque") == "holds");
    assert!(with(&robot(7, "0.05"), &vec![ask(12.0, 0.2)], "wrist torque") == "fails");
    assert!(with(&robot(7, "0.05"), &vec![ask(3.5, 11.0)], "wrist torque") == "fails");
    assert!(verdict(&robot(7, "null"), "precision") == "not known");
    assert!(verdict(&robot(7, "0.05"), "precision") == "holds");
    assert!(verdict(&robot(7, "0.8"), "precision") == "fails");
    assert!(verdict(&robot(7, "null"), "load") == "not known");
    assert!(verdict(&robot(5, "0.05"), "freedom") == "fails");
    assert!(verdict(&robot(6, "0.05"), "freedom") == "holds");
}

#[test]
fn the_whole_job_counts_only_when_nothing_failed_and_the_board_is_out_again() {
    let l = build_limits();
    let run = |over: bool, last: &str| -> Value {
        let left = r#"{"step": "connectors, cord and earth into the box", "did": "not attempted", "why": "a bench does it"}"#;
        json(&format!(r#"{{"robot": "x", "mm": 1.0, "err_mm": 0.0, "seed": 0, "deepest_mm": 0.1, "build": [{}, {{"step": "lid on", "did": "", "why": "", "wire_over_rim": {}, "corners_mm": [[0.0, 0.1, 0.6]]}}], "teardown": [{}]}}"#, left, over, last))
    };
    let out = r#"{"step": "board out", "did": "done", "why": "", "steady_share": 0.4}"#;
    let count = |r: Value| any::whole(&vec![r], &l, 1.0)[0].at("whole_job_done").int();
    assert!(count(run(false, out)) == 1);
    assert!(count(run(true, out)) == 0);                // a step failed on the way
    assert!(count(run(false, "")) == 0);                  // it stopped before the end
    let mut broke = run(false, out);
    broke.set("deepest_mm", place::value::f(5.0));       // solids sank into each other: thrown out
    assert!(count(broke) == 0);
    let mut swung = run(false, out);
    swung.set("off_plan_mm", place::value::f(54.0));     // every step was done, and on the way a joint was at its end stop
    assert!(count(swung) == 0);
    let steps = any::whole(&vec![run(false, out)], &l, 1.0);
    assert!(steps[0].at("steps").list().len() == 2);
}

#[test]
fn the_job_file_names_each_place_and_the_error_that_the_step_stood() {
    let run = json(r#"{"build": [{"step": "bench", "did": "not attempted"}, {"step": "lid on", "seconds": 8.0, "felt": {"along_n": 21.0, "across_n": 3.0, "twist_nm": 0.0, "bend_nm": 0.1}, "goes": [["grip", 9.0, 9.0, 125.0, 0.6], ["vac", 1.0, 2.0, 50.0, 0.6], ["vac", 1.0, 2.0, 5.0, 0.1]], "path": [["grip", 9.0, 9.0, 90.0, 0.0, 0, 0.0, 0.0], ["grip", 9.0, 9.0, 125.0, 0.4, 0, 0.0, 0.0], ["vac", 300.0, 9.0, 155.0, 0.5, 0, 0.0, 0.0], ["vac", 1.0, 2.0, 50.0, 2.0, 0, 0.0, 0.0], ["vac", 1.0, 2.0, 5.0, 3.5, 1, 21.0, 0.0]]}], "teardown": []}"#);
    let mut rows = Vec::new();
    for (size, off) in [(0.5, 0.0), (1.0, 0.9)] {
        let mut r = lid_on(off);
        r.set("size", place::value::f(size));
        rows.push(r);
    }
    let l = build_limits();
    let stands = any::stands(&rows, &|r: &Value| any::alone(r, &l), "step");
    let pairs = json(r#"{"tasks": [{"step": "lead", "hands_at_once": 2}]}"#);
    let job = any::job(&any::needs(&run), &stands, &pairs, &Vec::new(), &json(r#"{"solder": "not modelled"}"#), &json(r#"{"lid on": "a stuck gasket"}"#));
    let steps = job.at("revision_b").list();
    assert!(steps.len() == 1 && steps[0].at("step").text() == "lid on" && steps[0].at("tool").text() == "suction cups for the lid");
    assert!(steps[0].at("path").list().len() == 2 && steps[0].at("path").list()[1].list()[4].int() == 1);
    // the tool before it went away, and the ideal hand came over from another place: neither is a part of this step
    assert!(steps[0].at("path").list()[0].list()[0].num() == 1.0 && steps[0].at("path").list()[0].list()[3].num() == 0.0);
    assert!(steps[0].at("path").list()[1].list()[3].num() == 1.5);
    assert!(steps[0].at("not_worked_out").text() == "a stuck gasket");
    let stood = steps[0].at("error_it_stands").at("place_mm");
    assert!(stood.at("holds_to").num() == 0.5 && stood.at("first_fails_at").num() == 1.0 && stood.at("runs").int() == 2);
    assert!(job.at("revision_a_two_hands").list().len() == 1 && job.at("not_tried").list()[0].at("step").text() == "solder");
}
