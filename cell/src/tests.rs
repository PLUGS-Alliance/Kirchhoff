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
