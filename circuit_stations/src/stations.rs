//! The circuit stations, as bench/stations.py runs them: each writes its decks, has the solver answer them, and judges
//! the answers against limits read through the `Limits` port. What each station runs (times, steps, levels) comes
//! from bench/circuit.json, which bench/stations.py reads too.

use crate::deck::{write, Deck, Relay, Run, What};
use crate::design::{low, named, one, Design};
use crate::facts::{list, number, text, Facts};
use crate::judge::{class_b, noise, stands, steady};
use crate::numpy;
use crate::pyfmt::{fixed, general, json_number, percent, repr, round_int, round_to};
use crate::station::{finding, float, int, on, round_num, station, Finding, Num, Station};
use crate::Limits;
use gates::circuit::{Net, Nets};
use json::Json;
use solver::{Answer, Solver};

/// Why a station stopped: a fault that the Python Bench turns into a failed station (a run with no answer, a ValueError
/// or an ArithmeticError), or one that it lets through.
pub enum Fault {
    Station(String),
    Crash(String),
}

/// A fault of Python's own kinds: "ValueError: ..." or "ZeroDivisionError: ..." fails the station; any other stops.
pub fn fault(why: String) -> Fault {
    for kind in ["ValueError: ", "ZeroDivisionError: ", "ArithmeticError: ", "OverflowError: "] {
        if why.starts_with(kind) {
            return Fault::Station(String::from(&why[kind.len()..]));
        }
    }
    Fault::Crash(why)
}

macro_rules! k {
    ($e:expr) => {
        match $e {
            Ok(value) => value,
            Err(why) => return Err(fault(why)),
        }
    };
}

/// What a station needs: the design, the facts, the limits, the solver and how many decks it may solve at once.
pub struct Bench<'a, S: Solver, L: Limits> {
    pub design: &'a Design,
    pub facts: &'a Facts,
    pub limits: &'a L,
    pub solver: &'a mut S,
    pub workers: usize,
}

fn solve<S: Solver, L: Limits>(b: &mut Bench<S, L>, decks: Vec<(String, String)>, workers: usize) -> Vec<(String, Result<Answer, String>)> {
    let mut out = Vec::new();
    for told in b.solver.solve(&decks, workers) {
        out.push((told.name, told.answer));
    }
    out
}

/// The answer of one deck; a deck with none fails the station, as bench/stations.py's `need` does.
fn need<'x>(answers: &'x [(String, Result<Answer, String>)], name: &str) -> Result<&'x Answer, Fault> {
    for (key, answer) in answers {
        if key.as_str() == name {
            return match answer {
                Ok(answer) => Ok(answer),
                Err(why) => Err(Fault::Station(format!("{}: {}", name, why))),
            };
        }
    }
    Err(Fault::Crash(format!("KeyError: '{}'", name)))
}

fn divide(a: f64, b: f64) -> Result<f64, String> {
    if b == 0.0 {
        return Err(String::from("ZeroDivisionError: float division by zero"));
    }
    Ok(a / b)
}

fn the_link(design: &Design, answer: &Answer) -> Result<Vec<f64>, String> {
    answer.v(low(design.roles.link.as_str()).as_str(), low(design.roles.link_return.as_str()).as_str())
}

fn the_blades(design: &Design, answer: &Answer) -> Result<Vec<f64>, String> {
    let (live, neutral) = design.blades()?;
    answer.v(low(named(&live)?.as_str()).as_str(), low(named(&neutral)?.as_str()).as_str())
}

fn most(values: &[f64]) -> Result<f64, String> {
    numpy::max(values)
}

fn most_size(values: &[f64]) -> Result<f64, String> {
    numpy::most_size(values)
}

fn least(values: &[f64]) -> Result<f64, String> {
    numpy::min(values)
}

fn mask(t: &[f64], keep: &dyn Fn(f64) -> bool) -> Vec<bool> {
    let mut out = Vec::new();
    for x in t {
        out.push(keep(*x));
    }
    out
}

fn hertz(facts: &Facts) -> Result<f64, String> {
    facts.amount(&["mains", "hertz"])
}

fn stresses(design: &Design, facts: &Facts, answer: &Answer, start: f64) -> Result<Vec<Finding>, String> {
    let mut out = Vec::new();
    for s in stands(design, facts, answer, start, false)? {
        out.push(finding(&on(format!("part:{}", s.part).as_str()), s.what.as_str(), s.seen, round_num(s.most, 1), s.unit.as_str(), true));
    }
    Ok(out)
}

/// Power, losses, distortion and stress at four loads, with the order trimmed so that full load is full load.
pub fn loads<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let cycles = k!(facts.number(&["stations", "loads", "cycles"]));
    let step = k!(facts.number(&["stations", "loads", "step"]));
    let shares = k!(facts.numbers(&["stations", "loads", "shares"]));
    let stop = cycles / k!(hertz(facts));
    let first = k!(Run::new(facts, stop));
    let deck = k!(write(design, facts, &first, "full load, before the trim"));
    let answers = solve(b, vec![(String::from("loads-trim"), deck.text(step, first.stop))], 1);
    let answer = need(&answers, "loads-trim")?;
    let rated = k!(design.device_figure(&["rating", "power"]));
    let trim = k!(divide(rated, k!(steady(design, facts, &deck, answer, &first, 0.0)).sent));
    drop(answers);
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for share in &shares {
        let mut run = k!(Run::new(facts, stop));
        run.share = *share;
        run.trim = Some(trim);
        let deck = k!(write(design, facts, &run, format!("{} of full load", percent(*share, 0)).as_str()));
        let key = format!("loads-{}", fixed(*share, 2));
        decks.push((key.clone(), deck.text(step, run.stop)));
        runs.push((*share, key, run, deck));
    }
    let answers = solve(b, decks, b.workers);
    let mut at: Vec<(String, Json)> = Vec::new();
    let mut efficiencies: Vec<(String, f64)> = Vec::new();
    let mut findings = Vec::new();
    let mut full: Option<(f64, f64)> = None;
    let distortion = k!(b.limits.limit("distortion"));
    for (share, key, run, deck) in &runs {
        let answer = need(&answers, key.as_str())?;
        let got = k!(steady(design, facts, deck, answer, run, 0.0));
        let efficiency = round_to(k!(divide(got.sent, got.sent + got.lost)), 4);
        // Each part's loss, the largest first, from 5 mW.
        let mut order: Vec<(String, f64)> = got.losses.clone();
        let mut i = 1;
        while i < order.len() {
            let mut j = i;
            while j > 0 && -order[j - 1].1 > -order[j].1 {
                order.swap(j - 1, j);
                j -= 1;
            }
            i += 1;
        }
        let mut losses = Vec::new();
        for (part, watts) in &order {
            if *watts >= 0.005 {
                losses.push((part.clone(), float(round_to(*watts, 3))));
            }
        }
        let name = fixed(*share, 2);
        let (sent, lost) = (round_to(got.sent, 2), round_to(got.lost, 2));
        at.push((name.clone(), json::object(vec![
            ("sent", float(sent)),
            ("lost", float(lost)),
            ("efficiency", float(efficiency)),
            ("distortion", float(round_to(got.distortion, 4))),
            ("losses", Json::Object(losses)),
        ])));
        efficiencies.push((name, efficiency));
        findings.push(finding(
            &on("device"),
            format!("distortion of the current at {} load, as a share of the rated current", percent(*share, 0)).as_str(),
            got.distortion * 100.0,
            Num::Float(distortion * 100.0),
            "%",
            true,
        ));
        if *share == shares[shares.len() - 1] {
            full = Some((sent, lost));
            findings.extend(k!(stresses(design, facts, answer, 0.0)));
        }
    }
    // California's weights over the loads that we have.
    let weights = k!(b.limits.table("efficiency_weights"));
    let (mut top, mut bottom) = (0.0, 0.0);
    for (name, efficiency) in &efficiencies {
        let weight = match weights.get(name.as_str()) {
            Some(w) => k!(number(w)),
            None => return Err(Fault::Crash(format!("KeyError: '{}'", name))),
        };
        top += weight * efficiency;
        bottom += weight;
    }
    let weighted = round_to(top / bottom, 4);
    let (sent, lost) = match full {
        Some(both) => both,
        None => return Err(Fault::Crash(String::from("KeyError: the full load"))),
    };
    let says = format!("{} W sent and {} W lost at full load; {} on the weighted mean", repr(sent), repr(lost), percent(weighted, 2));
    Ok(Some(station("loads", says, findings, vec![
        (String::from("trim"), float(round_to(trim, 4))),
        (String::from("loads"), Json::Object(at)),
        (String::from("weighted_efficiency"), float(weighted)),
    ])))
}

/// A table's numbers as written: each with its text as Python's `str` gives it.
fn levels(table: &Json) -> Result<Vec<(f64, String)>, String> {
    let mut out = Vec::new();
    for item in list(table)? {
        match item {
            Json::Number(t) => out.push((number(item)?, json_number(t.as_str()))),
            _ => return Err(String::from("a level that is no number")),
        }
    }
    Ok(out)
}

/// The combination wave on the plug, at both peaks of the mains, up to category B's 6 kV and 3 kA.
pub fn surge<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let at = k!(facts.number(&["stations", "surge", "at"]));
    let stop = k!(facts.number(&["stations", "surge", "stop"]));
    let step = k!(facts.number(&["stations", "surge", "step"]));
    let reported = k!(facts.number(&["stations", "surge", "reported"]));
    let hz = k!(hertz(facts));
    let mut sides = Vec::new();
    for pair in k!(list(k!(facts.fact(&["stations", "surge", "sides"])))) {
        let both = k!(list(pair));
        sides.push((k!(text(&both[0])), k!(number(&both[1]))));
    }
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for (kv, kv_text) in k!(levels(&k!(b.limits.table("surge_levels")))) {
        for (side, angle) in &sides {
            for gives in [false, true] {
                let name = format!("surge-{}kV-{}{}", kv_text, side, if gives { "-saturated" } else { "" });
                let mut run = k!(Run::new(facts, stop));
                run.surge = Some((kv * 1000.0, at));
                run.angle = angle - at * hz;
                run.whole = false;
                run.saturated = gives;
                let deck = k!(write(design, facts, &run, name.as_str()));
                decks.push((name.clone(), deck.text(step, run.stop)));
                runs.push((kv_text.clone(), name, deck));
            }
        }
    }
    let answers = solve(b, decks, b.workers);
    // The worst of each (level, part, what): its value, limit and unit.
    let mut worst: Vec<((String, String, String), (f64, Num, String))> = Vec::new();
    let mut fuses = Vec::new();
    for part in design.of(&["fuse"]) {
        let (x, y) = k!(design.ends(part.as_str()));
        if !k!(design.joins(part.as_str())).is_empty() && design.power.has(&x) && design.power.has(&y) {
            fuses.push(part);
        }
    }
    let ground = low(design.roles.panel_return.as_str());
    let melt = k!(facts.amount(&["defaults", "fuse", "melt"]));
    let mut figures = Vec::new();
    for (kv, name, deck) in &runs {
        let answer = need(&answers, name.as_str())?;
        let t = answer.time();
        let keep = mask(t, &|x: f64| x >= at);
        for s in k!(stands(design, facts, answer, at, true)) {
            let key = (kv.clone(), s.part.clone(), s.what.clone());
            let mut found = false;
            for entry in worst.iter_mut() {
                if entry.0 == key {
                    found = true;
                    if s.seen > entry.1 .0 {
                        entry.1 = (s.seen, s.most, s.unit.clone());
                    }
                }
            }
            if !found {
                worst.push((key, (s.seen, s.most, s.unit.clone())));
            }
        }
        let mut taken: Vec<(String, Json)> = Vec::new();
        for e in &deck.elements {
            if e.what == What::R && design.has_part(e.part.as_str()) {
                let kind = k!(design.kind(e.part.as_str()));
                if kind == "varistor" || kind == "tvs" {
                    let volts = k!(answer.v(e.a.as_str(), e.b.as_str()));
                    let mut amps = Vec::new();
                    for v in &volts {
                        amps.push(v / e.value);
                    }
                    let far = low(k!(named(&k!(design.ends(e.part.as_str())).1)).as_str()).replace(ground.as_str(), "0");
                    let across = k!(answer.v(e.a.as_str(), far.as_str()));
                    let row = json::object(vec![
                        ("amps", int(round_int(k!(most_size(&numpy::kept(&amps, &keep)))))),
                        ("volts", int(round_int(k!(most_size(&numpy::kept(&across, &keep)))))),
                    ]);
                    let mut placed = false;
                    for entry in taken.iter_mut() {
                        if entry.0 == e.part {
                            entry.1 = row.clone();
                            placed = true;
                        }
                    }
                    if !placed {
                        taken.push((e.part.clone(), row));
                    }
                }
            }
        }
        for fuse in &fuses {
            let mut squares = None;
            for e in &deck.elements {
                if e.part == *fuse && e.what == What::R {
                    let volts = k!(answer.v(e.a.as_str(), e.b.as_str()));
                    let mut sq = Vec::new();
                    for v in &volts {
                        let amps = v / e.value;
                        sq.push(amps * amps);
                    }
                    squares = Some(sq);
                    break;
                }
            }
            let Some(sq) = squares else {
                return Err(Fault::Crash(String::from("StopIteration")));
            };
            let square = numpy::trapezoid(&numpy::kept(&sq, &keep), &numpy::kept(t, &keep));
            let key = (kv.clone(), fuse.clone(), String::from("square of the current over time"));
            let mut placed = false;
            for entry in worst.iter_mut() {
                if entry.0 == key {
                    placed = true;
                    if square > entry.1 .0 {
                        entry.1 = (square, Num::Float(k!(design.figure_or(fuse.as_str(), "melt", melt))), String::from("A2s"));
                    }
                }
            }
            if !placed && square > 0.0 {
                worst.push((key, (square, Num::Float(k!(design.figure_or(fuse.as_str(), "melt", melt))), String::from("A2s"))));
            }
        }
        let filled = k!(most(&numpy::kept(&k!(the_link(design, answer)), &keep)));
        let plug = k!(most_size(&numpy::kept(&k!(the_blades(design, answer)), &keep)));
        figures.push((name.clone(), json::object(vec![("link", int(round_int(filled))), ("plug", int(round_int(plug))), ("taken", Json::Object(taken))])));
    }
    let mut findings = Vec::new();
    for ((kv, part, what), (value, limit, unit)) in &worst {
        if what.as_str() != "peak current" && *value > reported * limit.value() {
            findings.push(finding(&on(format!("part:{}", part).as_str()), format!("{} in a surge of {} kV", what, kv).as_str(), *value, round_num(*limit, 1), unit.as_str(), true));
        }
    }
    let mut top: Option<usize> = None;
    let mut k = 0;
    while k < findings.len() {
        let ratio = k!(divide(findings[k].value, findings[k].limit.value()));
        match top {
            None => top = Some(k),
            Some(best) => {
                if ratio > findings[best].value / findings[best].limit.value() {
                    top = Some(k);
                }
            }
        }
        k += 1;
    }
    let says = match top {
        Some(t) => {
            let f = &findings[t];
            let part = if f.on[0].len() > 5 { String::from(&f.on[0][5..]) } else { String::new() };
            format!("the hardest hit is {}, {}: {} of {} {}", part, f.what, fixed(f.value, 0), fixed(f.limit.value(), 0), f.unit)
        }
        None => String::from("nothing is hit"),
    };
    Ok(Some(station("surge", says, findings, figures)))
}

fn relays_closing(relays: &[String], at: f64, closed: bool) -> Vec<(String, Relay)> {
    let mut out = Vec::new();
    for part in relays {
        out.push((part.clone(), Relay::Times(vec![(at, closed)])));
    }
    out
}

/// The rush through the contacts when they close, from the mains' zero crossing to its peak.
pub fn closing<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let relays = design.of(&["relay"]);
    if relays.is_empty() {
        return Ok(None);
    }
    let shut = k!(facts.number(&["stations", "closing", "shut"]));
    let stop = k!(facts.number(&["stations", "closing", "stop"]));
    let step = k!(facts.number(&["stations", "closing", "step"]));
    let lates = k!(facts.numbers(&["stations", "closing", "lates_ms"]));
    let hz = k!(hertz(facts));
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for late in &lates {
        let mut run = k!(Run::new(facts, stop));
        run.whole = false;
        run.converts = false;
        run.start = Some(0.0);
        run.angle = crate::deck::modulo((late * 1e-3 - shut) * hz, 1.0);
        run.relays = relays_closing(&relays, shut, true);
        let name = format!("closing-{}ms", general(*late));
        let deck = k!(write(design, facts, &run, name.as_str()));
        decks.push((name.clone(), deck.text(step, run.stop)));
        runs.push((*late, name, deck));
    }
    let answers = solve(b, decks, b.workers);
    let mut figures = Vec::new();
    let mut amps_each = Vec::new();
    for (late, name, deck) in &runs {
        let answer = need(&answers, name.as_str())?;
        let keep = mask(answer.time(), &|x: f64| x > shut);
        let mut amps = 0.0;
        for e in &deck.elements {
            if e.part == relays[0] && e.what == What::R {
                let volts = k!(answer.v(e.a.as_str(), e.b.as_str()));
                let mut through = Vec::new();
                for v in &volts {
                    through.push(v / e.value);
                }
                amps = k!(most_size(&numpy::kept(&through, &keep)));
            }
        }
        let rounded = round_to(amps, 1);
        amps_each.push(rounded);
        figures.push((format!("{} ms after zero", general(*late)), json::object(vec![("amps", float(rounded)), ("link", float(round_to(k!(most(&k!(the_link(design, answer)))), 1)))])));
    }
    let mut peak = amps_each[0];
    for a in &amps_each {
        if *a > peak {
            peak = *a;
        }
    }
    let inrush = k!(facts.amount(&["defaults", "relay", "inrush"]));
    let mut findings = Vec::new();
    for part in &relays {
        findings.push(finding(&on(format!("part:{}", part).as_str()), "rush when its contact closes at the mains' peak", peak, Num::Float(round_to(k!(design.figure_or(part.as_str(), "inrush", inrush)), 1)), "A", true));
    }
    let says = format!("{} A when the contacts close at the peak, {} A at the zero crossing", fixed(peak, 1), fixed(amps_each[0], 1));
    Ok(Some(station("closing", says, findings, figures)))
}

/// With one relay closed and the other open, the link stays empty. If the other has welded, the link fills through
/// the bridge's own diodes.
pub fn weld<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let relays = design.of(&["relay"]);
    if relays.len() < 2 {
        return Ok(None);
    }
    let closes_at = k!(facts.number(&["stations", "weld", "closes"]));
    let stop = k!(facts.number(&["stations", "weld", "stop"]));
    let step = k!(facts.number(&["stations", "weld", "step"]));
    let mut cases = vec![String::from("sound")];
    for part in &relays {
        cases.push(part.clone());
    }
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for name in &cases {
        for closes in &relays {
            if closes == name {
                continue;
            }
            let mut run = k!(Run::new(facts, stop));
            run.whole = false;
            run.converts = false;
            run.start = Some(0.0);
            for part in &relays {
                let how = if part == name { Relay::Welded } else if part == closes { Relay::Times(vec![(closes_at, true)]) } else { Relay::Times(vec![(0.0, false)]) };
                run.relays.push((part.clone(), how));
            }
            let key = format!("weld-{}-{}-closes", name, closes);
            let deck = k!(write(design, facts, &run, key.as_str()));
            decks.push((key.clone(), deck.text(step, run.stop)));
            runs.push((name.clone(), closes.clone(), key));
        }
    }
    let answers = solve(b, decks, b.workers);
    let (mut sound, mut welded) = (Vec::new(), Vec::new());
    let mut figures = Vec::new();
    let mut findings = Vec::new();
    let seen = k!(b.limits.limit("weld_seen"));
    for (name, closes, key) in &runs {
        let answer = need(&answers, key.as_str())?;
        let link = k!(the_link(design, answer));
        let volts = link[link.len() - 1];
        figures.push((key.clone(), float(round_to(volts, 1))));
        if name.as_str() == "sound" {
            sound.push(volts);
        } else {
            welded.push(volts);
            findings.push(finding(&on(format!("part:{}", name).as_str()), format!("link voltage that tells that it has welded, 0.1 s after {} closes", closes).as_str(), volts, Num::Float(seen), "V", false));
        }
    }
    let most_sound = k!(most(&sound));
    let least_welded = k!(least(&welded));
    findings.push(finding(&on(format!("net:{}", design.roles.link).as_str()), "link voltage with one sound contact closed, so that a sound relay isn't called welded", most_sound, Num::Float(k!(b.limits.limit("weld_sound"))), "V", true));
    let says = format!("the link stays at {} V with sound contacts and reaches {} V or more with a welded one", fixed(most_sound, 0), fixed(least_welded, 0));
    Ok(Some(station("weld", says, findings, figures)))
}

fn clip(x: f64, low: f64, high: f64) -> f64 {
    numpy::minimum(numpy::maximum(x, low), high)
}

/// What the chip's pins read of the mains while the relays are open, and it has to decide whether to close them.
pub fn sensing<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let relays = design.of(&["relay"]);
    let chip = design.chip();
    let Some(chip) = chip else {
        return Ok(None);
    };
    if relays.is_empty() {
        return Ok(None);
    }
    let stop = k!(facts.number(&["stations", "sensing", "stop"]));
    let step = k!(facts.number(&["stations", "sensing", "step"]));
    let cycles = k!(facts.number(&["stations", "sensing", "cycles"]));
    let least_read = k!(facts.number(&["stations", "sensing", "least"]));
    let line_pin = k!(facts.text(&["nets", "reads", "line"]));
    let neutral_pin = k!(facts.text(&["nets", "reads", "neutral"]));
    let mut open = k!(Run::new(facts, stop));
    open.whole = false;
    open.converts = false;
    open.start = Some(0.0);
    open.relays = relays_closing(&relays, 0.0, false);
    let mut closed = k!(Run::new(facts, stop));
    closed.whole = false;
    closed.converts = false;
    let mut decks = Vec::new();
    for (name, run) in [("open", &open), ("closed", &closed)] {
        let deck = k!(write(design, facts, run, name));
        decks.push((format!("sensing-{}", name), deck.text(step, stop)));
    }
    let answers = solve(b, decks, b.workers);
    let line_net = k!(named(&k!(design.pin(chip.as_str(), line_pin.as_str()))));
    let neutral_net = k!(named(&k!(design.pin(chip.as_str(), neutral_pin.as_str()))));
    let ground = low(design.roles.ground.as_str());
    let top = k!(facts.amount(&["chip", "supply"]));
    let hz = k!(hertz(facts));
    let mut figures = Vec::new();
    let mut reads = Vec::new();
    for name in ["open", "closed"] {
        let answer = need(&answers, format!("sensing-{}", name).as_str())?;
        let t = answer.time();
        let from = t[t.len() - 1] - cycles / hz;
        let keep = mask(t, &|x: f64| x > from);
        let a = numpy::kept(&k!(answer.v(low(line_net.as_str()).as_str(), ground.as_str())), &keep);
        let c = numpy::kept(&k!(answer.v(low(neutral_net.as_str()).as_str(), ground.as_str())), &keep);
        // The converter reads nothing below its ground or above its supply.
        let mut gap = Vec::new();
        let mut i = 0;
        while i < a.len() {
            gap.push(clip(a[i], 0.0, top) - clip(c[i], 0.0, top));
            i += 1;
        }
        let read = k!(most(&gap));
        reads.push(read);
        figures.push((String::from(name), json::object(vec![
            ("line", Json::List(vec![float(round_to(k!(least(&a)), 3)), float(round_to(k!(most(&a)), 3))])),
            ("neutral", Json::List(vec![float(round_to(k!(least(&c)), 3)), float(round_to(k!(most(&c)), 3))])),
            ("difference", float(round_to(read, 4))),
        ])));
    }
    let share = if reads[1] > least_read { reads[0] / reads[1] } else { 0.0 };
    let findings = vec![finding(
        &[format!("net:{}", line_net), format!("net:{}", neutral_net)],
        "what the chip reads of the mains with the relays open, as a share of what there is",
        share * 100.0,
        Num::Float(k!(b.limits.limit("sensing_share")) * 100.0),
        "%",
        false,
    )];
    Ok(Some(station("sensing", format!("with the relays open the chip reads {} of the mains", percent(share, 0)), findings, figures)))
}

/// The plug is pulled at full power. The program takes `seen` to notice, then the stage stops and the relays let go.
pub fn unplugged<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let relays = design.of(&["relay"]);
    let pulled = k!(facts.number(&["stations", "unplugged", "pulled"]));
    let stop = k!(facts.number(&["stations", "unplugged", "stop"]));
    let seen = k!(facts.number(&["stations", "unplugged", "seen"]));
    let step = k!(facts.number(&["stations", "unplugged", "step"]));
    let angles = k!(facts.numbers(&["stations", "unplugged", if relays.is_empty() { "angles_without_relays" } else { "angles" }]));
    let release_default = k!(facts.amount(&["defaults", "relay", "release"]));
    let mut release = 0.0;
    let mut first = true;
    for part in &relays {
        let r = k!(design.figure_or(part.as_str(), "release", release_default));
        if first || r > release {
            release = r;
        }
        first = false;
    }
    let mut cases: Vec<(String, Option<String>)> = vec![(String::from("sound"), None)];
    for part in &relays {
        cases.push((format!("{}-welded", part), Some(part.clone())));
    }
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for (name, stuck) in &cases {
        for angle in &angles {
            let mut run = k!(Run::new(facts, stop));
            run.whole = false;
            run.pulled = Some(pulled);
            run.off = Some(pulled + seen);
            run.angle = *angle;
            for part in &relays {
                let how = if Some(part.clone()) == *stuck { Relay::Welded } else { Relay::Times(vec![(0.0, true), (pulled + seen + release, false)]) };
                run.relays.push((part.clone(), how));
            }
            let key = format!("unplugged-{}-{}", name, general(*angle));
            let deck = k!(write(design, facts, &run, key.as_str()));
            decks.push((key.clone(), deck.text(step, stop)));
            runs.push((name.clone(), key));
        }
    }
    let answers = solve(b, decks, b.workers);
    let touch = k!(b.limits.limit("touch_voltage"));
    let touch_time = k!(b.limits.limit("touch_time"));
    let mut figures = Vec::new();
    let mut worst: Vec<(String, f64)> = Vec::new();
    for (name, key) in &runs {
        let answer = need(&answers, key.as_str())?;
        let t = answer.time();
        let mut volts = Vec::new();
        for v in k!(the_blades(design, answer)) {
            volts.push(v.abs());
        }
        let mut after = Vec::new();
        for x in t {
            after.push(x - pulled);
        }
        let mut over = Vec::new();
        let mut late_keep = Vec::new();
        let mut on_keep = Vec::new();
        let mut i = 0;
        while i < after.len() {
            if volts[i] > touch && after[i] > 0.0 {
                over.push(after[i]);
            }
            late_keep.push(after[i] > touch_time);
            on_keep.push(after[i] > 0.0);
            i += 1;
        }
        let late = if over.is_empty() { 0.0 } else { k!(most(&over)) };
        let left_values = numpy::kept(&volts, &late_keep);
        let left = if left_values.is_empty() { 0.0 } else { k!(most(&left_values)) };
        let link = k!(the_link(design, answer));
        figures.push((key.clone(), json::object(vec![
            ("peak", int(round_int(k!(most(&numpy::kept(&volts, &on_keep)))))),
            ("last_over_34V_ms", float(round_to(late * 1e3, 1))),
            ("most_after_100ms", float(round_to(left, 1))),
            ("link_peak", int(round_int(k!(most(&numpy::kept(&link, &on_keep)))))),
        ])));
        let mut placed = false;
        for entry in worst.iter_mut() {
            if entry.0 == *name {
                placed = true;
                if left > entry.1 {
                    entry.1 = left;
                }
            }
        }
        if !placed {
            worst.push((name.clone(), if left > 0.0 { left } else { 0.0 }));
        }
    }
    let mut findings = Vec::new();
    let mut largest = 0.0;
    let mut first = true;
    for (name, stuck) in &cases {
        let mut places = vec![format!("net:{}", design.roles.line), format!("net:{}", design.roles.neutral)];
        let how = match stuck {
            Some(part) => {
                places.push(format!("part:{}", part));
                format!("with {} welded", part)
            }
            None => String::from("as built"),
        };
        let mut value = 0.0;
        for (key, w) in &worst {
            if key == name {
                value = *w;
            }
        }
        if first || value > largest {
            largest = value;
        }
        first = false;
        findings.push(finding(&places, format!("voltage on the blades 0.1 s after unplugging, {}", how).as_str(), value, Num::Float(touch), "V", true));
    }
    Ok(Some(station("unplugged", format!("the blades have {} V or less from 0.1 s on", fixed(largest, 0)), findings, figures)))
}

/// Noise on both lines as a test house reads it, from 150 kHz to 5 MHz.
pub fn radio<S: Solver, L: Limits>(b: &mut Bench<S, L>, trim: f64) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let cycles = k!(facts.number(&["stations", "noise", "cycles"]));
    let step = k!(facts.number(&["stations", "noise", "step"]));
    let mut run = k!(Run::new(facts, cycles / k!(hertz(facts))));
    run.lisn = true;
    run.earth = true;
    run.trim = Some(trim);
    let deck = k!(write(design, facts, &run, "radio noise"));
    let answers = solve(b, vec![(String::from("noise"), deck.text(step, run.stop))], 1);
    let answer = need(&answers, "noise")?;
    let low_edge = k!(facts.number(&["judge", "noise", "low"]));
    let high_edge = k!(facts.number(&["judge", "noise", "high"]));
    let band = k!(facts.number(&["judge", "noise", "band"]));
    let bands = k!(facts.numbers(&["judge", "noise", "bands"]));
    let mut line = Vec::new();
    for pair in k!(list(&k!(b.limits.table("noise_line")))) {
        let both = k!(list(pair));
        line.push((k!(number(&both[0])), k!(number(&both[1]))));
    }
    let mut figures = Vec::new();
    let mut findings = Vec::new();
    let mut worst_all: Option<f64> = None;
    for (side, net) in [("plug_l", design.roles.line.clone()), ("plug_n", design.roles.neutral.clone())] {
        let (hz, level) = k!(noise(answer, facts, side));
        let limit = class_b(&hz, &line);
        let mut over = Vec::new();
        let mut kept_hz = Vec::new();
        let mut kept_level = Vec::new();
        let mut i = 0;
        while i < hz.len() {
            if hz[i] >= low_edge && hz[i] <= high_edge {
                over.push(level[i] - limit[i]);
                kept_hz.push(hz[i]);
                kept_level.push(level[i]);
            }
            i += 1;
        }
        if over.is_empty() {
            return Err(Fault::Station(String::from("attempt to get argmax of an empty sequence")));
        }
        let at = numpy::argmax(&over);
        let worst = round_to(over[at], 1);
        let at_khz = round_int(kept_hz[at] / 1e3);
        let mut in_bands = Vec::new();
        for f in &bands {
            let mut near = Vec::new();
            let mut i = 0;
            while i < hz.len() {
                if (hz[i] - f).abs() < band {
                    near.push(level[i] - limit[i]);
                }
                i += 1;
            }
            in_bands.push((format!("{} kHz", (f / 1e3) as i64), float(round_to(k!(most(&near)), 1))));
        }
        figures.push((net.clone(), json::object(vec![
            ("worst", float(worst)),
            ("at_kHz", int(at_khz)),
            ("level", float(round_to(kept_level[at], 1))),
            ("bands", Json::Object(in_bands)),
        ])));
        findings.push(finding(&on(format!("net:{}", net).as_str()), format!("noise over the limit for homes, at {} kHz", at_khz).as_str(), worst, Num::Float(0.0), "dB", true));
        worst_all = Some(match worst_all {
            None => worst,
            Some(w) => if worst > w { worst } else { w },
        });
    }
    let worst = worst_all.unwrap_or(0.0);
    let says = format!("{} dB {} the limit for homes at its worst", fixed(worst.abs(), 0), if worst > 0.0 { "over" } else { "under" });
    Ok(Some(station("noise", says, findings, figures)))
}

fn dict_has(row: &[(String, Json)], key: &str) -> Option<f64> {
    for (k, v) in row {
        if k.as_str() == key {
            return number(v).ok();
        }
    }
    None
}

/// Each power part fails shorted while the inverter feeds the mains. The fuse has to melt, or the current has to stay
/// one that the parts stand. Then each resistor that empties the filter fails open, and the plug is pulled: the blades
/// have to be safe to touch in the same time as when the design is whole. Until Bench version 2 that voltage was told
/// and not judged.
pub fn broken<S: Solver, L: Limits>(b: &mut Bench<S, L>) -> Result<Option<Station>, Fault> {
    let (design, facts) = (b.design, b.facts);
    let r = design.roles.clone();
    let panel = Nets::of(&[r.panel.as_str(), r.panel_return.as_str()]);
    let (live, neutral) = k!(design.blades());
    let mut blades = Nets::new();
    blades.add(&live);
    blades.add(&neutral);
    let mut fuses = Vec::new();
    for part in design.of(&["fuse"]) {
        let (x, y) = k!(design.ends(part.as_str()));
        if !k!(design.joins(part.as_str())).is_empty() && (blades.has(&x) || blades.has(&y)) {
            fuses.push(part);
        }
    }
    let at = k!(facts.number(&["stations", "broken", "at"]));
    let stop = k!(facts.number(&["stations", "broken", "stop"]));
    let step = k!(facts.number(&["stations", "broken", "step"]));
    let short = k!(facts.number(&["stations", "broken", "short"]));
    let noticed = k!(facts.number(&["stations", "broken", "noticed"]));
    let mut cases: Vec<(String, (Net, Net, f64))> = Vec::new();
    let mut candidates = design.of(&["fet-high", "varistor", "tvs"]);
    for part in design.of(&["cap"]) {
        let (x, y) = k!(design.ends(part.as_str()));
        if design.power.has(&x) && design.power.has(&y) {
            candidates.push(part);
        }
    }
    for part in &candidates {
        let (x, y) = k!(design.ends(part.as_str()));
        if panel.has(&x) || panel.has(&y) {
            continue; // the panel gives 9.2 A into a short and no more, and the transformer's windings stand that
        }
        cases.push((part.clone(), (x, y, short)));
    }
    for part in design.of(&["diode"]) {
        let (a, kk) = k!(design.ends(part.as_str()));
        if kk == one(r.link.as_str()) && design.power.has(&a) {
            // Through the winding behind it, which is a short for the mains.
            let otherwise = k!(facts.amount(&["defaults", "transformer", "secondary_ohms"]));
            let mut most_ohms: Option<f64> = None;
            for t in design.of(&["transformer"]) {
                let o = k!(design.figure_or(t.as_str(), "secondary_ohms", otherwise));
                most_ohms = Some(match most_ohms {
                    None => o,
                    Some(m) => if o > m { o } else { m },
                });
            }
            let Some(m) = most_ohms else {
                return Err(Fault::Station(String::from("max() arg is an empty sequence")));
            };
            let value = (one(r.link.as_str()), one(r.link_return.as_str()), short + m);
            let mut placed = false;
            for entry in cases.iter_mut() {
                if entry.0 == *part {
                    entry.1 = value.clone();
                    placed = true;
                }
            }
            if !placed {
                cases.push((part.clone(), value));
            }
        }
    }
    let mut runs = Vec::new();
    let mut decks = Vec::new();
    for (part, (x, y, ohms)) in &cases {
        for (how, off) in [("noticed", Some(at + noticed)), ("unnoticed", None)] {
            let mut run = k!(Run::new(facts, stop));
            run.whole = false;
            run.broken = Some((x.clone(), y.clone(), *ohms, at));
            run.off = off;
            let key = format!("broken-{}-{}", part, how);
            let deck = k!(write(design, facts, &run, key.as_str()));
            decks.push((key.clone(), deck.text(step, stop)));
            runs.push((part.clone(), String::from(how), key, deck));
        }
    }
    let answers = solve(b, decks, b.workers);
    let mut figures: Vec<(String, Vec<(String, Json)>)> = Vec::new();
    let mut findings = Vec::new();
    let melt_default = k!(facts.amount(&["defaults", "fuse", "melt"]));
    for (part, how, key, deck) in &runs {
        let answer = need(&answers, key.as_str())?;
        let t = answer.time();
        let fuse = if fuses.is_empty() { None } else { Some(fuses[0].clone()) };
        let mut amps: Option<Vec<f64>> = None;
        if let Some(f) = &fuse {
            for e in &deck.elements {
                if e.part == *f && e.what == What::R {
                    let volts = k!(answer.v(e.a.as_str(), e.b.as_str()));
                    let mut a = Vec::new();
                    for v in &volts {
                        a.push(v / e.value);
                    }
                    amps = Some(a);
                    break;
                }
            }
        }
        let (Some(fuse), Some(amps)) = (fuse, amps) else {
            findings.push(finding(&on(format!("part:{}", part).as_str()), "a fuse that opens when it fails shorted", 0.0, Num::Int(1), "", false));
            continue;
        };
        let mut sofar = vec![0.0];
        let mut running = 0.0;
        let mut i = 1;
        while i < amps.len() {
            running += 0.5 * (amps[i] * amps[i] + amps[i - 1] * amps[i - 1]) * (t[i] - t[i - 1]);
            sofar.push(running);
            i += 1;
        }
        let place = numpy::searchsorted(t, at);
        let base = if place == 0 { sofar[sofar.len() - 1] } else { sofar[place - 1] };
        for value in sofar.iter_mut() {
            *value -= base;
        }
        let melt = k!(design.figure_or(fuse.as_str(), "melt", melt_default));
        let after = mask(t, &|x: f64| x > at);
        let last = sofar[sofar.len() - 1];
        let mut row: Vec<(String, Json)> = vec![
            (String::from("peak"), int(round_int(k!(most_size(&numpy::kept(&amps, &after)))))),
            (String::from("rms"), float(round_to((last / (stop - at)).sqrt(), 2))),
        ];
        let places = vec![format!("part:{}", fuse), format!("part:{}", part)];
        if last >= melt {
            let kk = numpy::searchsorted(&sofar, melt);
            let mut zero = t.len() - 1;
            let mut j = kk;
            while j + 1 < t.len() {
                if amps[j] * amps[j + 1] <= 0.0 {
                    zero = j;
                    break;
                }
                j += 1;
            }
            let mut until = Vec::new();
            let mut i = 0;
            while i < t.len() {
                until.push(after[i] && t[i] <= t[zero]);
                i += 1;
            }
            let peak = round_int(k!(most_size(&numpy::kept(&amps, &until))));
            row[0].1 = int(peak);
            row.push((String::from("melts_after_ms"), float(round_to((t[kk] - at) * 1e3, 2))));
            row.push((String::from("let_through"), int(round_int(sofar[zero]))));
            findings.push(finding(&places, format!("current that the fuse has to break when {} fails shorted, {}", part, how).as_str(), peak as f64, Num::Float(k!(design.figure_or(fuse.as_str(), "breaking", k!(facts.amount(&["defaults", "fuse", "breaking"]))))), "A", true));
        } else {
            let rms = round_to((last / (stop - at)).sqrt(), 2);
            findings.push(finding(&places, format!("current that goes on when {} fails shorted and the fuse holds, {}", part, how).as_str(), rms, Num::Float(k!(design.figure_or(fuse.as_str(), "rated", k!(facts.amount(&["defaults", "fuse", "rated"]))))), "A", true));
        }
        figures.push((String::from(&key[7..]), row));
    }
    let mut tracks = Vec::new();
    for (_, row) in &figures {
        if let Some(through) = dict_has(row, "let_through") {
            tracks.push(through);
        }
    }
    if !tracks.is_empty() {
        // Onderdonk's formula for copper, from the track's start to copper's melting at 1083 degC, for a track as wide
        // as IPC-2221 makes it for the fuse's rating (I = 0.048 dT^0.44 A^0.725, A in square mils; 645.16e-6 mm2 a
        // square mil, 1973.5 circular mils a mm2). The fuse's arc would lower what it lets through, and no deck has the
        // arc, so this is the most.
        let thickness = k!(facts.number(&["stations", "broken", "track", "thickness"]));
        let rise = k!(facts.number(&["stations", "broken", "track", "rise"]));
        let start = k!(facts.number(&["stations", "broken", "track", "start"]));
        let rated = k!(design.figure_or(fuses[0].as_str(), "rated", k!(facts.amount(&["defaults", "fuse", "rated"]))));
        let wide = (rated / 0.048 / rise.powf_almost_nearest(0.44)).powf_almost_nearest(1.0 / 0.725) * 645.16e-6 / thickness;
        let square = wide * thickness * 1973.5;
        let stands = square * square * ((1083.0 - start) / (234.0 + start) + 1.0).log10_nearest() / 33.0;
        let mut largest = tracks[0];
        for x in &tracks {
            if *x > largest {
                largest = *x;
            }
        }
        findings.push(finding(&on(format!("net:{}", r.board_line).as_str()), "square of the current over time that the fuse lets through, beside what its track stands", largest, Num::Int(round_int(stands)), "A2s", true));
    }
    // A resistor that carries the main current (bench/kinds.json) is no bleeder.
    let opened = ["stations", "broken", "open"];
    let o_pulled = k!(facts.number(&[opened[0], opened[1], opened[2], "pulled"]));
    let o_off = k!(facts.number(&[opened[0], opened[1], opened[2], "off"]));
    let o_stop = k!(facts.number(&[opened[0], opened[1], opened[2], "stop"]));
    let o_release = k!(facts.number(&[opened[0], opened[1], opened[2], "release"]));
    let o_after = k!(facts.number(&[opened[0], opened[1], opened[2], "after"]));
    let o_step = k!(facts.number(&[opened[0], opened[1], opened[2], "step"]));
    let most_drain = k!(facts.number(&["stations", "broken", "most_drain"]));
    let inside = design.divided();
    let mut slow = Vec::new();
    let mut slow_decks = Vec::new();
    for part in design.of(&["res"]) {
        let (x, y) = k!(design.ends(part.as_str()));
        let reach = |n: &Net| design.power.has(n) || inside.has(n);
        let barred = panel.has(&x) || panel.has(&y) || x == one(r.bridge_return.as_str()) || y == one(r.bridge_return.as_str());
        if reach(&x) && reach(&y) && k!(design.figure_or(part.as_str(), "ohms", 0.0)) < most_drain && !barred && k!(design.joins(part.as_str())).is_empty()
            && (inside.has(&x) || inside.has(&y) || (design.power.has(&x) && design.power.has(&y)))
        {
            let mut run = k!(Run::new(facts, o_stop));
            run.whole = false;
            run.pulled = Some(o_pulled);
            run.off = Some(o_off);
            run.lost = vec![part.clone()];
            for relay in design.of(&["relay"]) {
                run.relays.push((relay, Relay::Times(vec![(0.0, true), (o_release, false)])));
            }
            let key = format!("open-{}", part);
            let deck: Deck = k!(write(design, facts, &run, key.as_str()));
            slow_decks.push((key.clone(), deck.text(o_step, o_stop)));
            slow.push(key);
        }
    }
    let answers = solve(b, slow_decks, b.workers);
    let touch = k!(b.limits.limit("touch_voltage"));
    for key in &slow {
        let answer = need(&answers, key.as_str())?;
        let late = mask(answer.time(), &|x: f64| x > o_after);
        let blades_left = k!(most_size(&numpy::kept(&k!(the_blades(design, answer)), &late)));
        let part = &key[5..];
        let places = vec![format!("net:{}", r.line), format!("net:{}", r.neutral), format!("part:{}", part)];
        findings.push(finding(&places, format!("voltage on the blades 0.1 s after unplugging, with {} open", part).as_str(), blades_left, Num::Float(touch), "V", true));
        figures.push((key.clone(), vec![(String::from("blades_after_100ms"), float(round_to(blades_left, 1)))]));
    }
    let mut open_most = 0.0;
    let mut melts = 0;
    let mut slowest: Option<f64> = None;
    let mut seen_open = false;
    for (_, row) in &figures {
        if let Some(v) = dict_has(row, "blades_after_100ms") {
            if !seen_open || v > open_most {
                open_most = v;
            }
            seen_open = true;
        }
        if let Some(v) = dict_has(row, "melts_after_ms") {
            melts += 1;
            slowest = Some(match slowest {
                None => v,
                Some(s) => if v > s { v } else { s },
            });
        }
    }
    let mut says = format!("{} of {} shorts melt the fuse, the slowest after {} ms; ", melts, runs.len(), fixed(slowest.unwrap_or(0.0), 1));
    if seen_open {
        says.push_str(&format!("with one resistor of the bleeder open the blades have {} V after 0.1 s", fixed(open_most, 0)));
    } else {
        says.push_str("no resistor empties the filter, so none was opened");
    }
    let mut all = Vec::new();
    for (key, row) in figures {
        all.push((key, Json::Object(row)));
    }
    Ok(Some(station("broken", says, findings, all)))
}

/// Whether the stage can empty in each period at the mains' peak and full load, as its program takes for granted.
pub fn stage<L: Limits>(design: &Design, facts: &Facts, limits: &L) -> Result<Station, Fault> {
    let volts = k!(design.device_figure(&["panel", "best_voltage"]));
    let henries = k!(design.device_figure(&["stage", "magnetising"]));
    let watts = 2.0 * k!(design.device_figure(&["rating", "power"])) / k!(design.device_figure(&["stage", "share"])) / k!(design.device_figure(&["stage", "phases"]));
    let period = 1.0 / k!(design.device_figure(&["stage", "switching"]));
    let on_time = (2.0 * henries * watts * period).sqrt() / volts;
    let peak = k!(design.device_figure(&["rating", "voltage"])) * k!(facts.number(&["stations", "stage", "low_mains"])) * 2.0f64.sqrt();
    let off_time = on_time * volts * k!(design.device_figure(&["stage", "secondary"])) / k!(design.device_figure(&["stage", "primary"])) / peak;
    let (fills, empties) = (on_time / period, off_time / period);
    let findings = vec![
        finding(&on("device"), "the share of a period that the stage needs to fill and empty at the peak", (fills + empties) * 100.0, Num::Float(k!(limits.limit("stage_period")) * 100.0), "%", true),
        finding(&on("device"), "the share of a period that a switch is on", fills * 100.0, Num::Float(k!(limits.limit("switch_on_share")) * 100.0), "%", true),
    ];
    Ok(station("stage", format!("at the peak it fills for {} and empties for {} of a period", percent(fills, 0), percent(empties, 0)), findings, Vec::new()))
}
