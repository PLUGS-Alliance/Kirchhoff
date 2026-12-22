//! The station for the relays at the mains: that a sound inverter starts, that a welded or a dead contact is caught before the
//! power stage runs, how near to a crossing of the mains the contacts meet, and how soon after a trip they are open.

use crate::findings::{least, most, report, Finding};
use crate::plan::{self, Plan};
use crate::rig::{any_build, plain, run, Begins, Case, Contact, Dice, Event, Outcome};
use crate::trip::save;
use crate::verdict::each;
use control::Flaw;
use device::amount::round;
use device::Device;
use std::sync::Arc;
use units::Quantity;

/// One start of any build on any healthy mains, with these contacts.
pub fn any_start(plan: &Plan, dice: &mut Dice, contacts: [Contact; 2]) -> Case {
    let build = any_build(plan, dice);
    let mut case = plain(plan, Event::None, 1.2, (dice.next() * 1.0e15) as u64, build);
    case.volts = plan.volts * dice.from(plan.rules.low_voltage + 0.03, plan.rules.high_voltage - 0.03);
    case.hertz = dice.from(plan.rules.good_low_frequency + 0.1, plan.rules.good_high_frequency - 0.1);
    case.fifth = dice.from(-0.03, 0.03);
    case.seventh = dice.from(-0.02, 0.02);
    case.power = dice.from(0.1, 1.0);
    case.phase = dice.next();
    case.begins = Begins::Waiting;
    case.contacts = contacts;
    case
}

/// The share of these runs that did as `good` says, in percent.
fn share(found: &Vec<Outcome>, good: &dyn Fn(&Outcome) -> bool) -> f64 {
    let mut count = 0;
    for one in found {
        if good(one) {
            count += 1;
        }
    }
    100.0 * count as f64 / found.len() as f64
}

/// How far from a crossing the mains is at a time of a run, in seconds.
fn from_crossing(case: &Case, time: f64) -> f64 {
    let halves = 2.0 * (case.phase + case.hertz * time);
    let part = halves - (halves as i64) as f64;
    (if part > 0.5 { 1.0 - part } else { part }) / (2.0 * case.hertz)
}

pub fn station(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let (first, second) = match (&plan.relays[0], &plan.relays[1]) {
        (Some(first), Some(second)) => (first, second),
        // It feeds the mains, so with fewer than two relays there is a line that nothing opens. That is a fail, and not a
        // station with nothing to do.
        (one, other) => {
            let found = [one, other].iter().filter(|relay| relay.is_some()).count();
            let says = format!("a relay opens {} of its 2 lines, so the other {} joined to the mains", found, if found == 1 { "stays" } else { "2 stay" });
            return report(out, "relay", &says, &vec![least(&["device"], "lines that a relay parts from the mains", found as f64, 2.0, "")], "");
        }
    };
    let set = plan::settings(device, &plan)?;
    let (line, neutral) = (format!("part:{}", first.part), format!("part:{}", second.part));
    let both: [&str; 2] = [&line, &neutral];
    let mut dice = Dice::new(11);
    let mut all: Vec<Finding> = Vec::new();

    // A sound one starts, and its contacts meet near a crossing.
    let mut cases = Vec::new();
    for _ in 0..size {
        cases.push(any_start(&plan, &mut dice, [Contact::Good, Contact::Good]));
    }
    let sound = each(&plan, &set, &cases);
    let mut starts = String::from("line contact closes in ms,neutral contact closes in ms,hertz,ms from a crossing,volts\n");
    let (mut off, mut mean, mut volts, mut met, mut began, mut alone) = (0.0, 0.0, 0.0, 0, 0.0, 0.0);
    for k in 0..sound.len() {
        let one = &sound[k];
        if let Some(at) = one.began {
            if at > began { began = at; }
        }
        if one.link_alone > alone {
            alone = one.link_alone;
        }
        // The last contact to close makes the circuit.
        if let (Some(last), Some(_)) = (one.closings.last(), one.began) {
            let far = from_crossing(&cases[k], last.0);
            let build = &cases[k].build;
            starts.push_str(&format!("{},{},{},{},{}\n", round(first.close * build.close[0] * 1000.0, 2), round(second.close * build.close[1] * 1000.0, 2),
                round(cases[k].hertz, 2), round(far * 1000.0, 2), round(last.2, 1)));
            mean += far;
            met += 1;
            if far > off { off = far; }
            let size = if last.2 < 0.0 { -last.2 } else { last.2 };
            if size > volts { volts = size; }
        }
    }
    save(out, "relay-starts.csv", &starts)?;
    let mean = if met > 0 { mean / met as f64 } else { 0.0 };
    all.push(least(&["device"], "sound inverters that start after the wait", share(&sound, &|one| one.began.is_some() && one.tripped.is_none()), 100.0, "%"));
    let weld = device.si("control.weld_volts", Quantity::Voltage)?;
    all.push(most(&["net:LINK"], "link voltage with one sound contact closed, so that a sound relay isn't called welded", alone, weld, "V"));
    all.push(most(&both, "how far from a crossing of the mains the contacts meet", off * 1000.0, device.si("rules.crossing", Quantity::Time)? * 1000.0, "ms"));

    // One start, traced: the first that did not go well, or else the first.
    let mut which = 0;
    for k in (0..sound.len()).rev() {
        if sound[k].began.is_none() || sound[k].tripped.is_some() {
            which = k;
        }
    }
    let traced = run(&plan, &set, &cases[which], true);
    let mut rows = String::from("milliseconds,volts,amperes,link volts,contacts\n");
    for row in &traced.trace {
        rows.push_str(&format!("{},{},{},{},{}\n", round(row[0] * 1000.0, 2), round(row[1], 1), round(row[2], 3), round(row[5], 1), row[7]));
    }
    save(out, "relay-start.csv", &rows)?;

    // One that is wrong never runs its power stage, and the program knows what is wrong.
    let fewer = size / 4;
    let mut wrong = |contacts: [Contact; 2], on: &[&str], what: &str, says: &dyn Fn(Flaw) -> bool| -> Vec<Outcome> {
        let mut cases = Vec::new();
        for _ in 0..fewer {
            cases.push(any_start(&plan, &mut dice, contacts));
        }
        let found = each(&plan, &set, &cases);
        all.push(least(on, what, share(&found, &|one| one.began.is_none() && says(one.flaw)), 100.0, "%"));
        found
    };
    wrong([Contact::Welded, Contact::Good], &[&line], "inverters whose line contact is welded that are held off and say so", &|flaw| match flaw { Flaw::LineWelded => true, _ => false });
    wrong([Contact::Good, Contact::Welded], &[&neutral], "inverters whose neutral contact is welded that are held off and say so", &|flaw| match flaw { Flaw::NeutralWelded => true, _ => false });
    wrong([Contact::Welded, Contact::Welded], &both, "inverters with both contacts welded that are held off and say so", &|flaw| match flaw { Flaw::BothWelded => true, _ => false });
    wrong([Contact::Dead, Contact::Good], &[&line], "inverters whose line contact never closes that are held off and say so", &|flaw| match flaw { Flaw::StaysOpen => true, _ => false });
    wrong([Contact::Good, Contact::Dead], &[&neutral], "inverters whose neutral contact never closes that are held off and say so", &|flaw| match flaw { Flaw::StaysOpen => true, _ => false });

    // After a trip both contacts open, and the power stage is off long before.
    let mut cases = Vec::new();
    for k in 0..size {
        let build = any_build(&plan, &mut dice);
        let at = 0.5 + dice.from(0.0, 0.1);
        // A profile that pauses under `least_voltage` trips there only after a while, so its trips come from over `most_voltage`.
        let far = if plan.rules.sag_time.is_some() {
            dice.from(plan.rules.most_voltage + 0.02, plan.rules.most_voltage + 0.08)
        } else {
            dice.from(0.0, plan.rules.least_voltage - 0.02)
        };
        let event = if k % 2 == 0 { Event::Opens(at) } else { Event::Sags(at, 9.0, far) };
        // Long enough for the island to end by the profile's rule.
        let long = if plan.rules.island > 0.3 { plan.rules.island + 0.5 } else { 0.5 };
        let mut case = plain(&plan, event, at + long, (dice.next() * 1.0e15) as u64, build);
        case.power = dice.from(0.1, 1.0);
        case.phase = dice.next();
        case.after = 0.06;
        cases.push(case);
    }
    let gone = each(&plan, &set, &cases);
    let (mut late, mut middle, mut count) = (0.0, 0.0, 0);
    for one in &gone {
        let took = match (one.tripped, one.opened) {
            (Some(at), Some(opened)) => opened - at,
            _ => 9.0,
        };
        middle += took;
        count += 1;
        if took > late { late = took; }
    }
    all.push(most(&both, "time from the end of the power until both contacts are open", late * 1000.0, device.si("rules.apart", Quantity::Time)? * 1000.0, "ms"));
    let figures = format!(
        "    \"starts\": {},\n    \"longest_from_the_wait_to_the_first_power_ms\": {},\n    \"contacts_meet_off_a_crossing_ms\": {{\"mean\": {}, \"most\": {}}},\n    \"volts_when_they_meet_most\": {},\n    \"link_with_one_contact_closed_most_volts\": {},\n    \"trips\": {},\n    \"trip_to_contacts_open_ms\": {{\"mean\": {}, \"most\": {}}}",
        sound.len(), round((began - 0.1) * 1000.0, 1), round(mean * 1000.0, 2), round(off * 1000.0, 2), round(volts, 1), round(alone, 1), count, round(middle / count as f64 * 1000.0, 2), round(late * 1000.0, 2)
    );
    let says = format!("both contacts are open {} ms after a trip at the latest, they meet {} ms from a crossing at most, and no welded or dead contact lets the power stage run",
        round(late * 1000.0, 1), round(off * 1000.0, 1));
    let held = all.iter().all(|one: &Finding| one.holds());
    report(out, "relay", if held { says.as_str() } else { "a finding about the relays does not hold" }, &all, &figures)
}
