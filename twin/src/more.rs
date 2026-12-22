//! Four stations for what the trip station leaves out: a voltage that jumps and a plug that is pulled, the sun and the ramp, a
//! house with more in it than one inverter and a plain load, and the shape of the current.

use crate::findings::{least, most, not_run, report, Finding};
use crate::plan::{self, Plan};
use crate::trip::{opens, save};
use crate::rig::{any_build, plain, run, Begins, Case, Contact, Dice, Event, Outcome};
use crate::verdict::{any_island, each, healthy, island, run_all, Kind, Trial};
use control::Settings;
use device::amount::round;
use device::Device;
use std::sync::Arc;
use units::Quantity;

fn larger(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

/// One run of any build on healthy mains, until this event.
fn any_run(plan: &Plan, dice: &mut Dice, event: Event, ends: f64, power: f64) -> Case {
    let build = any_build(plan, dice);
    let mut case = plain(plan, event, ends, (dice.next() * 1.0e15) as u64, build);
    case.power = power;
    case.phase = dice.next();
    case.volts = plan.volts * dice.from(0.94, 1.06);
    case.hertz = dice.from(plan.hertz - 0.3, plan.hertz + 0.3);
    case.fifth = dice.from(-0.03, 0.03);
    case.seventh = dice.from(-0.02, 0.02);
    case.weak = 3.0f64.powf(dice.from(-1.0, 1.0));
    case
}

/// The longest time from `from` until the last power, or 9 s if one never let go.
fn longest(found: &Vec<Outcome>, from: &dyn Fn(usize) -> f64) -> (f64, f64) {
    let (mut most, mut sum) = (0.0, 0.0);
    for k in 0..found.len() {
        let one = &found[k];
        let took = match one.tripped {
            Some(at) => larger(one.last_power, at) - from(k),
            None => 9.0,
        };
        sum += took;
        most = larger(most, took);
    }
    (most, sum / found.len() as f64)
}

/// The fast stop: mains that jump, healthy mains that must not set it off, a plug that is pulled, and a contact that falls
/// open by itself.
pub fn jump(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let set = plan::settings(device, &plan)?;
    let mut dice = Dice::new(21);
    let mut all: Vec<Finding> = Vec::new();
    let mut figures = Vec::new();

    let from = device.si("rules.jump_voltage", Quantity::Share)?;
    let within = device.si("rules.jump_time", Quantity::Time)?;
    let jump = round(from * 100.0, 0);
    let (mut cases, mut starts) = (Vec::new(), Vec::new());
    for _ in 0..size {
        let at = 0.5 + dice.from(0.0, 0.05);
        let to = dice.from(from, from + 0.13);
        let mut case = any_run(&plan, &mut dice, Event::None, at + 0.3, 1.0);
        case.power = dice.from(0.1, 1.0);
        case.volts = plan.volts;
        case.event = Event::Sags(at, 9.0, to);
        cases.push(case);
        starts.push(at);
    }
    let (worst, mean) = longest(&each(&plan, &set, &cases), &|k| starts[k]);
    all.push(most(&["net:LG"], &format!("time from a jump of the mains to {} % or more until the power ends", round(from * 100.0, 0)), worst * 1000.0, within * 1000.0, "ms"));
    figures.push(format!("    \"jumps\": {},\n    \"jump_to_no_power_ms\": {{\"mean\": {}, \"most\": {}}}", size, round(mean * 1000.0, 2), round(worst * 1000.0, 2)));

    // The same kinds of healthy mains as in the trip station.
    let trials = healthy(&plan, &mut dice, size / 2);
    let count = trials.len();
    let mut wrong = 0;
    for one in run_all(&plan, &set, &trials) {
        if one.wrong() {
            wrong += 1;
        }
    }
    all.push(most(&["net:LG"], "healthy mains that cut the inverter off", 100.0 * wrong as f64 / count as f64, plan.rules.nuisance * 100.0, "%"));
    figures.push(format!("    \"healthy_runs\": {},\n    \"healthy_runs_cut_off\": {}", count, wrong));

    // A neighbour's load goes, and the mains' voltage is a little higher from then on. The power may dip, and has to come back.
    let mut cases = Vec::new();
    let mut other = Dice::new(22);
    for _ in 0..size / 8 {
        let to = other.from(1.03, 1.06);
        let mut case = any_run(&plan, &mut other, Event::Sags(1.0, 9.0, to), 3.0, 1.0);
        case.power = other.from(0.1, 1.0);
        case.volts = plan.volts * other.from(0.96, 1.0);
        cases.push(case);
    }
    let mut back = 100.0;
    for one in each(&plan, &set, &cases) {
        let powers = &one.powers;
        let share = if powers.len() < 25 || powers[8] <= 0.0 { 0.0 } else { 100.0 * powers[powers.len() - 2] / powers[8] };
        back = if share < back { share } else { back };
    }
    all.push(least(&["net:LF"], "power two seconds after a small rise of the mains' voltage, as a part of what it was", back, 95.0, "%"));
    figures.push(format!("    \"small_rises\": {},\n    \"power_after_a_small_rise_percent\": {}", size / 8, round(back, 2)));

    // The grid loses a power station, and its frequency slides. It needs its power most then. The program may ask whether the mains are
    // there, which costs a little of the power, and no more.
    let mut kept = 100.0;
    let mut other = Dice::new(24);
    let mut rows = Vec::new();
    for rate in [0.1, 0.3, 1.0, 3.0] {
        let (mut least_kept, mut mean_kept) = (100.0, 0.0);
        let mut cases = Vec::new();
        for k in 0..size / 4 {
            let mut case = any_run(&plan, &mut other, Event::None, 2.0, 1.0);
            case.hertz = plan.hertz + other.from(-0.1, 0.1);
            case.event = Event::Slides(1.0, if k % 2 == 0 { -rate } else { rate }, 0.7);
            case.power = other.from(0.5, 1.0);
            cases.push(case);
        }
        for one in each(&plan, &set, &cases) {
            let powers = &one.powers;
            let (mut before, mut during) = (0.0, 0.0);
            for k in 0..8 {
                before += powers[2 + k];
                during += powers[10 + k];
            }
            let kept = if before <= 0.0 { 0.0 } else { 100.0 * during / before };
            least_kept = if kept < least_kept { kept } else { least_kept };
            mean_kept += kept / cases.len() as f64;
        }
        rows.push(format!("      {{\"hertz_a_second\": {}, \"runs\": {}, \"least_kept_percent\": {}, \"mean_kept_percent\": {}}}", rate, cases.len(), round(least_kept, 2), round(mean_kept, 2)));
        kept = if least_kept < kept { least_kept } else { kept };
    }
    all.push(least(&["net:LF"], "power while the grid's frequency slides by up to 3 Hz a second, as a part of what it was", kept, 90.0, "%"));
    figures.push(format!("    \"slides\": [\n{}\n    ]", rows.join(",\n")));

    // The plug comes out, at several powers, with sound relays and with either one welded.
    let safe = device.si("rules.touch_time", Quantity::Time)?;
    let mut rows = Vec::new();
    let both = plan.relays[0].is_some() && plan.relays[1].is_some();
    let (mut slowest, mut highest, mut link) = (0.0, 0.0, 0.0);
    for (name, contacts) in [
        ("sound relays", [Contact::Good, Contact::Good]), ("the line's contact welded", [Contact::Welded, Contact::Good]),
        ("the neutral's contact welded", [Contact::Good, Contact::Welded]),
    ] {
        if name != "sound relays" && !both {
            continue;
        }
        let mut late = 0.0;
        // A profile that pauses keeps its contacts closed until its count runs out, so the run lasts until then.
        let long = if plan.rules.island > 0.3 { plan.rules.island + 0.5 } else { 0.4 };
        for power in [0.1, 0.25, 0.5, 0.75, 1.0] {
            let (mut cases, mut starts) = (Vec::new(), Vec::new());
            for _ in 0..size / 4 {
                let at = 0.5 + dice.from(0.0, 0.0167 * 60.0 / plan.hertz);
                let mut case = any_run(&plan, &mut dice, Event::Unplugged(at), at + long, power);
                case.contacts = contacts;
                case.after = 0.12;
                cases.push(case);
                starts.push(at);
            }
            let found = each(&plan, &set, &cases);
            let (mut stops, mut mean, mut quiet, mut peak, mut charged) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for k in 0..found.len() {
                let one = &found[k];
                let took = one.tripped.unwrap_or(9.0) - starts[k];
                stops = larger(stops, took);
                mean += took / found.len() as f64;
                quiet = larger(quiet, if one.tripped.is_some() { one.last_volts - starts[k] } else { 9.0 });
                peak = larger(peak, one.peak);
                charged = larger(charged, one.link_peak);
            }
            late = larger(late, quiet);
            slowest = larger(slowest, stops);
            highest = larger(highest, peak);
            link = larger(link, charged);
            rows.push(format!(
                "      {{\"with\": \"{}\", \"power\": {}, \"stops_in_ms\": {{\"mean\": {}, \"most\": {}}}, \"under_34_V_in_ms\": {}, \"most_volts_at_the_blades\": {}, \"most_volts_on_the_link\": {}}}",
                name, power, round(mean * 1000.0, 2), round(stops * 1000.0, 2), round(quiet * 1000.0, 2), round(peak, 0), round(charged, 0)
            ));
        }
        all.push(most(&["net:L", "net:N"], &format!("time from pulling the plug until the blades have under {} V for good, with {}", plan.rules.touch, name), late * 1000.0, safe * 1000.0, "ms"));
    }
    if let Some(surge) = &plan.surge {
        all.push(most(&["net:LG"], "highest voltage at the outlet after the plug is pulled", highest, surge.clamp, "V"));
    }
    figures.push(format!("    \"unplugged\": [\n{}\n    ]", rows.join(",\n")));

    // The mains go and only a little load stays. The trip station draws loads near the inverter's power, for those live longest.
    // With less, the current has nowhere to go, and the voltage rises for everything in the house. So has the
    // charge: nothing but the load takes it away.
    let mut other = Dice::new(23);
    let (mut rows, mut summit, mut late, mut swell, mut charged) = (Vec::new(), 0.0, 0.0, 0.0, 0.0);
    let mut over = vec![0.0; plan.surges.len()];
    for (low, high) in [(0.02, 0.1), (0.1, 0.3), (0.3, 0.6), (0.6, 0.85)] {
        let mut cases = Vec::new();
        for k in 0..size * 15 {
            let seed = (other.next() * 1.0e15) as u64;
            let mut case = any_island(&plan, &set, &mut other, seed).case;
            case.real = other.from(low, high);
            let watts = plan.watts * case.power;
            if k % 2 == 0 {
                // What swings in the load goes with the load, as in the rule's own test, and not with the inverter's power.
                case.quality = other.from(0.0, 1.0) * plan.rules.quality * case.real;
            } else {
                // The capacitors of lamps and chargers that take next to nothing, and no coil: up to 20 of 0.5 uF.
                case.quality = 6.283185307179586 * plan.hertz * plan.volts * plan.volts * other.from(0.0, 1.0e-5) / watts;
                case.reactive = -1.0;
            }
            case.after = 0.15;
            case.iron = true;
            cases.push(case);
        }
        let found = each(&plan, &set, &cases);
        let (mut peak, mut long, mut stored, mut lives, mut feeds, mut count, mut slow) = (0.0, 0.0, 0.0, 0.0, 0.0, 0, 0);
        let (mut swells, mut swelled, mut sums) = (0.0, 0.0, vec![0.0; plan.surges.len()]);
        for k in 0..found.len() {
            let (one, from) = (&found[k], opens(&cases[k]));
            let ends = match one.tripped { Some(at) => larger(one.last_power, at), None => 9.0 + from };
            peak = larger(peak, one.peak);
            stored = larger(stored, one.link_peak);
            lives = larger(lives, ends - from);
            if let Some(first) = one.first_high {
                count += 1;
                long = larger(long, one.last_high - first);
                feeds = larger(feeds, ends - first);
                if ends - first > within {
                    slow += 1;
                }
            }
            if let Some(first) = one.first_swell {
                swelled = larger(swelled, ends - first);
            }
            swells = larger(swells, one.swell);
            for (most, took) in sums.iter_mut().zip(one.high_for.iter()) {
                *most = larger(*most, *took);
            }
        }
        summit = larger(summit, peak);
        late = larger(late, swelled);
        swell = larger(swell, swells);
        charged = larger(charged, stored);
        for (most, took) in over.iter_mut().zip(sums.iter()) {
            *most = larger(*most, *took);
        }
        let sums: Vec<String> = sums.iter().map(|long| format!("{}", round(long * 1000.0, 2))).collect();
        rows.push(format!("      {{\"load_over_power\": [{}, {}], \"runs\": {}, \"most_volts_at_the_outlet\": {}, \"ms_over_each_bound\": [{}], \"ms_of_fundamental_over_{}_percent\": {}, \"ms_from_there_to_the_last_power\": {}, \"runs_with_a_moment_over_{}_percent\": {}, \"ms_from_such_a_moment_to_the_last_power\": {}, \"runs_where_that_is_over_17\": {}, \"ms_from_the_first_to_the_last_moment_over_it\": {}, \"most_volts_on_the_link\": {}, \"lives_ms\": {}}}",
            low, high, cases.len(), round(peak, 0), sums.join(", "), jump, round(swells * 1000.0, 2), round(swelled * 1000.0, 2), jump, count, round(feeds * 1000.0, 2), slow, round(long * 1000.0, 2), round(stored, 0), round(lives * 1000.0, 1)));
    }
    all.push(most(&["net:LG"], &format!("time from {} % at the outlet until the power ends, when the mains go and little load stays", jump), late * 1000.0, within * 1000.0, "ms"));
    all.push(most(&["net:LG"], &format!("longest time with {} % at the outlet, when the mains go and little load stays", jump), swell * 1000.0, 1000.0 / plan.hertz, "ms"));
    for (bound, long) in plan.surges.iter().zip(over.iter()) {
        let name = if bound.1 > 0.0 { format!("time with more than {} V at the outlet, all moments added up, when the mains go and little load stays", round(bound.0, 0)) } else { String::from("highest voltage at the outlet when the mains go and little load stays") };
        all.push(if bound.1 > 0.0 { most(&["net:LG"], &name, long * 1000.0, bound.1 * 1000.0, "ms") } else { most(&["net:LG"], &name, summit, bound.0, "V") });
    }
    if let Some(surge) = &plan.link_surge {
        all.push(most(&["net:LINK"], "highest voltage on the link when the mains go and little load stays", charged, surge.clamp, "V"));
    }
    figures.push(format!("    \"little_load\": [\n{}\n    ]", rows.join(",\n")));

    // A contact that falls open by itself: the house's mains stays healthy, and only the link tells.
    if plan.relays[0].is_some() {
        let (mut cases, mut starts) = (Vec::new(), Vec::new());
        for _ in 0..size * 2 {
            let at = 0.5 + dice.from(0.0, 0.0167 * 60.0 / plan.hertz);
            let power = dice.from(0.1, 1.0);
            cases.push(any_run(&plan, &mut dice, Event::Drops(at), at + 0.4, power));
            starts.push(at);
        }
        let found = each(&plan, &set, &cases);
        let (mut stops, mut charged) = (0.0, 0.0);
        for k in 0..found.len() {
            stops = larger(stops, found[k].tripped.unwrap_or(9.0) - starts[k]);
            charged = larger(charged, found[k].link_peak);
        }
        let name = match &plan.relays[0] { Some(relay) => format!("part:{}", relay.part), None => String::from("device") };
        all.push(most(&[&name, "net:LINK"], "time from a contact falling open under power until the power stage stops", stops * 1000.0, within * 1000.0, "ms"));
        if let Some(surge) = &plan.link_surge {
            all.push(most(&["net:LINK"], "highest voltage on the link when a contact falls open or the plug is pulled", larger(charged, link), surge.clamp, "V"));
        }
        figures.push(format!("    \"contact_falls_open\": {{\"stops_in_ms\": {}, \"most_volts_on_the_link\": {}}}", round(stops * 1000.0, 2), round(charged, 0)));
    }
    let says = format!("the power ends {} ms after a jump to {} % at the latest, and {} ms after the plug is pulled", round(worst * 1000.0, 1), jump, round(slowest * 1000.0, 1));
    report(out, "jump", &says, &all, &figures.join(",\n"))
}

/// The share of what the panel could have given that the tracker took, in percent: the mean and the least.
fn taken(found: &Vec<Outcome>) -> (f64, f64) {
    let (mut sum, mut low) = (0.0, 100.0);
    for one in found {
        let share = if one.tripped.is_some() { 0.0 } else { 100.0 * one.taken / one.possible };
        sum += share;
        if share < low { low = share; }
    }
    (sum / found.len() as f64, low)
}

/// The sun: how much of the panel's best the tracker takes, when a cloud passes, when the light goes at once, and the ramp.
pub fn sun(device: &Device, out: &str, size: usize, whole: bool, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let set = plan::settings(device, &plan)?;
    let mut dice = Dice::new(31);
    let mut all: Vec<Finding> = Vec::new();
    let mut figures = Vec::new();
    let wanted = device.si("rules.tracked", Quantity::Share)? * 100.0;
    let with = |set: &Settings, dice: &mut Dice, light: f64, event: Event, ends: f64| -> Vec<Outcome> {
        let mut cases = Vec::new();
        for _ in 0..size {
            let mut case = any_run(&plan, dice, event, ends, 1.0);
            case.sun = light;
            case.fresh = true;
            cases.push(case);
        }
        each(&plan, set, &cases)
    };
    // Steady light. The tracker starts from the panel's nominal voltage, and after four seconds the count begins.
    let mut rows = Vec::new();
    let mut total = 0.0;
    for light in [1.0, 0.75, 0.5, 0.25, 0.1] {
        let (mean, low) = taken(&with(&set, &mut dice, light, Event::Clouds(4.0, 0.0, light, 0.0), 8.0));
        total += mean / 5.0;
        all.push(least(&["net:PV"], &format!("share taken at {} % light, of the panel's best or of the rated power if that is less", round(light * 100.0, 0)), mean, wanted, "%"));
        rows.push(format!("      {{\"light_percent\": {}, \"mean_percent\": {}, \"least_percent\": {}}}", round(light * 100.0, 0), round(mean, 2), round(low, 2)));
    }
    figures.push(format!("    \"steady\": [\n{}\n    ]", rows.join(",\n")));

    // A cloud, at three speeds.
    let mut rows = Vec::new();
    for rate in [0.1, 0.3, 1.0] {
        let (mean, low) = taken(&with(&set, &mut dice, 1.0, Event::Clouds(3.0, rate, 0.2, 0.8 / rate + 2.0), 3.0 + 1.6 / rate + 4.0));
        all.push(least(&["net:PV"], &format!("share of the panel's best taken while a cloud passes, {} % of full light a second", round(rate * 100.0, 0)), mean, wanted - 5.0, "%"));
        rows.push(format!("      {{\"percent_of_full_light_a_second\": {}, \"mean_percent\": {}, \"least_percent\": {}}}", round(rate * 100.0, 0), round(mean, 2), round(low, 2)));
    }
    figures.push(format!("    \"cloud\": [\n{}\n    ]", rows.join(",\n")));

    // The light goes at once, and comes back.
    let found = with(&set, &mut dice, 1.0, Event::Clouds(3.0, 1.0e6, 0.1, 1.0), 6.0);
    let (mean, low) = taken(&found);
    let (mut lowest, mut stayed) = (plan.panel_open, 0);
    for one in &found {
        if one.panel_low < lowest { lowest = one.panel_low; }
        if one.tripped.is_none() { stayed += 1; }
    }
    all.push(least(&["device"], "inverters that stay on when nine tenths of the light go at once", 100.0 * stayed as f64 / found.len() as f64, 100.0, "%"));
    figures.push(format!("    \"light_gone_at_once\": {{\"lowest_panel_volts\": {}, \"mean_percent\": {}, \"least_percent\": {}}}", round(lowest, 1), round(mean, 2), round(low, 2)));

    // The ramp, from the first power on. In the long station, all of it.
    let long = device.si("rules.ramp", Quantity::Time)?;
    let step = device.si("rules.ramp_step", Quantity::Share)? * 100.0;
    let mut cases = Vec::new();
    for _ in 0..4 {
        let mut case = any_run(&plan, &mut dice, Event::None, if whole { long + 8.0 } else { 12.0 }, 1.0);
        case.sun = 1.0;
        case.begins = Begins::Waiting;
        cases.push(case);
    }
    let (mut jump, mut quick, mut full) = (0.0, 9999.0, 0.0);
    for one in each(&plan, &set, &cases) {
        let powers = &one.powers;
        for k in 10..powers.len() {
            jump = larger(jump, 100.0 * (powers[k] - powers[k - 10]) / plan.watts);
        }
        let began = one.began.unwrap_or(0.0);
        let last = if powers.len() > 0 { powers[powers.len() - 1] } else { 0.0 };
        full = larger(full, 100.0 * last / plan.watts);
        for k in 0..powers.len() {
            if powers[k] > 0.95 * plan.watts && k as f64 * 0.1 - began < quick {
                quick = k as f64 * 0.1 - began;
            }
        }
    }
    all.push(most(&["device"], "greatest rise of the power in one second after a start, as a part of the rated one", jump, step, "%"));
    if whole {
        all.push(least(&["device"], "time from the first power to 95 % of the rated power", quick, 0.9 * long, "s"));
        all.push(most(&["net:PV"], "voltage of the open panel on the coldest day", device.si("panel.open_voltage", Quantity::Voltage)? * device.si("panel.cold", Quantity::Share)?, device.si("rules.panel_most", Quantity::Voltage)?, "V"));
    all.push(least(&["device"], "power at the end of the ramp, as a part of the rated one", full, 97.0, "%"));
    }
    figures.push(format!("    \"ramp\": {{\"greatest_rise_in_a_second_percent\": {}, \"seconds_to_95_percent\": {}, \"power_at_the_end_percent\": {}}}", round(jump, 2), if whole { round(quick, 0) } else { String::from("null") }, round(full, 1)));
    let says = format!("the tracker takes {} % of the panel's best on the mean of five lights, and after a start the power rises by {} % a second at most", round(total, 1), round(jump, 1));
    report(out, "sun", &says, &all, &figures.join(",\n"))
}

/// One island, traced for a picture.
pub fn picture(plan: &Plan, set: &Settings, case: &Case) -> String {
    let mut text = String::from("milliseconds after the mains went,volts,amperes,hertz of the control,motor's turns a minute\n");
    let traced = run(plan, set, case, true);
    for k in 0..traced.trace.len() {
        let row = &traced.trace[k];
        if k % 8 == 0 && row[0] > opens(case) - 0.05 {
            text.push_str(&format!("{},{},{},{},{}\n", round((row[0] - opens(case)) * 1000.0, 2), round(row[1], 1), round(row[2], 3), round(row[3], 3), round(row[8] * 60.0 / 6.283185307179586, 1)));
        }
    }
    text
}

/// Harder houses: two inverters, a motor, and an inverter that is still on its ramp.
pub fn house(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let set = plan::settings(device, &plan)?;
    let limit = plan.rules.island;
    let mut all: Vec<Finding> = Vec::new();
    let mut rows = Vec::new();
    let mut parts = Vec::new();
    for (name, kind) in [("one inverter", Kind::One), ("two inverters", Kind::Two), ("a motor in the house", Kind::Motor), ("an inverter on its ramp", Kind::Rising),
        ("a motor with a flywheel", Kind::Heavy), ("a fridge compressor", Kind::Fridge), ("a fan behind its own drive", Kind::Drive)] {
        let missing = match kind {
            Kind::Motor => plan.motor.is_none(),
            Kind::Heavy => plan.heavy.is_none(),
            Kind::Fridge => plan.fridge.is_none(),
            Kind::Drive => plan.drive.is_none(),
            _ => false,
        };
        if missing {
            continue;
        }
        let mut dice = Dice::new(41);
        let mut trials: Vec<Trial> = Vec::new();
        for _ in 0..size {
            let seed = (dice.next() * 1.0e15) as u64;
            trials.push(island(&plan, &set, &mut dice, seed, kind));
        }
        let (mut worst, mut mean, mut over, mut missed, mut which) = (0.0, 0.0, 0, 0, 0);
        let found = run_all(&plan, &set, &trials);
        for k in 0..found.len() {
            let one = &found[k];
            let took = one.took.unwrap_or(9.0);
            if took > worst {
                which = k;
            }
            worst = larger(worst, took);
            mean += took / size as f64;
            if took > 0.1 { over += 1; }
            if one.wrong() { missed += 1; }
        }
        // The longest one, traced for a picture.
        save(out, &format!("house-{}.csv", name.replace(" ", "-")), &picture(&plan, &set, &trials[which].case))?;
        all.push(most(&["net:LG"], &format!("longest island with {}", name), worst * 1000.0, limit * 1000.0, "ms"));
        parts.push(format!("{} ms with {}", round(worst * 1000.0, 1), name));
        rows.push(format!("      {{\"with\": \"{}\", \"islands\": {}, \"longest_ms\": {}, \"mean_ms\": {}, \"over_100_ms\": {}, \"over_the_limit\": {}}}", name, size, round(worst * 1000.0, 1), round(mean * 1000.0, 1), over, missed));
    }
    report(out, "house", &format!("the longest island lives {}", parts.join(", ")), &all, &format!("    \"islands\": [\n{}\n    ]", rows.join(",\n")))
}

/// The current's shape on good mains over many builds: its distortion at four loads, and the direct current in it.
pub fn wave(device: &Device, out: &str, size: usize, firmware: &str) -> Result<bool, String> {
    let plan = Arc::new(plan::read_with(device, firmware)?);
    let set = plan::settings(device, &plan)?;
    if size == 0 {
        return not_run(out, "wave", "no runs were asked for");
    }
    let rated = plan.watts / plan.volts;
    let direct = device.si("rules.direct", Quantity::Share)? * 100.0;
    let smooth = device.si("rules.direct_smooth", Quantity::Current)?;
    let mut dice = Dice::new(51);
    let mut all: Vec<Finding> = Vec::new();
    let mut rows = Vec::new();
    let (mut bent, mut flows, mut least_factor) = (0.0, 0.0, 1.0);
    for power in [0.25, 0.5, 0.75, 1.0] {
        let mut cases = Vec::new();
        for _ in 0..size {
            let mut case = any_run(&plan, &mut dice, Event::None, 3.0, power);
            // The test of the current is on mains with no harmonics of its own.
            case.fifth = 0.0;
            case.seventh = 0.0;
            case.weak = 1.0;
            case.cycles = 60.0;
            cases.push(case);
        }
        let (mut most_bent, mut most_flows, mut mean_bent, mut mean_flows, mut factor) = (0.0, 0.0, 0.0, 0.0, 1.0);
        for one in each(&plan, &set, &cases) {
            let flow = if one.direct < 0.0 { -one.direct } else { one.direct };
            most_bent = larger(most_bent, one.distortion);
            most_flows = larger(most_flows, flow);
            mean_bent += one.distortion / size as f64;
            mean_flows += flow / size as f64;
            if one.power_factor < factor { factor = one.power_factor; }
        }
        bent = larger(bent, most_bent);
        flows = larger(flows, most_flows);
        // Below half power the noise of a small current counts for more, and no rule asks for it.
        if power >= 0.5 && factor < least_factor {
            least_factor = factor;
        }
        all.push(most(&["net:LF"], &format!("distortion of the current at {} % of full load, against the rated current", round(power * 100.0, 0)), most_bent * 100.0, plan.rules.distortion * 100.0, "%"));
        rows.push(format!(
            "      {{\"load_percent\": {}, \"distortion_percent\": {{\"mean\": {}, \"most\": {}}}, \"direct_mA\": {{\"mean\": {}, \"most\": {}}}, \"least_power_factor\": {}}}",
            round(power * 100.0, 0), round(mean_bent * 100.0, 2), round(most_bent * 100.0, 2), round(mean_flows * 1000.0, 2), round(most_flows * 1000.0, 2), round(factor, 3)
        ));
    }
    all.push(most(&["net:LF"], "direct current in the output, as a part of the rated current", flows / rated * 100.0, direct, "%"));
    all.push(most(&["net:LF"], "direct current in the output, against the figure of the United Kingdom", flows * 1000.0, smooth * 1000.0, "mA"));
    all.push(least(&["net:LF"], "power factor from half power up", least_factor, device.si("rules.power_factor", Quantity::Share)?, ""));
    // What it declares: the most power and the most current, at any voltage of the mains that counts as good. And then the same with a
    // program gone wrong: it asks for all that the power stage can give, has forgotten the limits, and the sun is stronger than the test's.
    let declared = device.si("rating.most_current", Quantity::Current)?;
    let bright = device.si("rules.bright", Quantity::Share)?;
    let mut wild = set;
    wild.drive = 4000000000;
    wild.most_current = 1000000;
    wild.lean = 0;
    wild.drift = 0;
    wild.hunt.gain = 0;
    let (mut powers, mut amps, mut wild_amps) = (0.0, 0.0, 0.0);
    for (which, setting) in [(0, &set), (1, &wild)] {
        let mut cases = Vec::new();
        for k in 0..size {
            let mut case = any_run(&plan, &mut dice, Event::None, 3.0, 1.0);
            case.volts = plan.volts * (0.89 + 0.2 * k as f64 / size as f64);
            case.weak = 1.0;
            case.cycles = 60.0;
            case.sun = if k % 2 == 0 { bright } else { 1.0 };
            cases.push(case);
        }
        for one in each(&plan, setting, &cases) {
            if which == 0 {
                powers = larger(powers, one.sent);
                amps = larger(amps, one.amps);
            } else {
                wild_amps = larger(wild_amps, one.amps);
            }
        }
    }
    all.push(most(&["net:LF"], "power at full sun, as a part of the rated one", powers / plan.watts * 100.0, device.si("rules.over", Quantity::Share)? * 100.0, "%"));
    all.push(most(&["net:LF"], "current into the house, against the declared one", amps, declared, "A"));
    all.push(most(&["net:LF"], "current into the house from a program that has forgotten its limits, against the declared one", wild_amps, declared, "A"));
    rows.push(format!("      {{\"most_power_W\": {}, \"most_amps\": {}, \"most_amps_with_a_wild_program\": {}}}", round(powers, 1), round(amps, 2), round(wild_amps, 2)));
    let says = format!("the current has {} % of distortion and {} mA of direct current at most, over {} builds", round(bent * 100.0, 2), round(flows * 1000.0, 1), 4 * size);
    report(out, "wave", &says, &all, &format!("    \"loads\": [\n{}\n    ]", rows.join(",\n")))
}
