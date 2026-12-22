//! The schematic's translation into the plain numbers that the proved `circuit` crate checks: what each pin does, and
//! what voltages each net can have.
//!
//! The crate proves that voltages between resistors follow from the voltages round them. Where those come from is
//! not proved: they are stated by an agent, or read here from a device's pinout. `voltages` says which.

use crate::api::kind_name;
use crate::design::{is_battery, Design, Held, LEAST_VOLTS, MOST_VOLTS};
use crate::units::volts;
use board::Kind;
use circuit::{in_range, wired, Flaw, Level, Pass, Rating, Resistor, Role, Strain, Terminal, Through, Wired, Wiring};

/// A resistor of at most this many milliohms passes a supply on, and one of at most `SIGNAL` passes a signal on.
const SUPPLY: i64 = 100;
const SIGNAL: i64 = 10_000_000;

/// Where the pins are, as a part and a place in its device.
struct Where {
    part: usize,
    pin: usize,
}

fn every_pin(design: &Design) -> Vec<Where> {
    let mut all = Vec::new();
    let mut part = 0;
    while part < design.parts.len() {
        let mut pin = 0;
        while pin < design.parts[part].nets.len() {
            all.push(Where { part, pin });
            pin += 1;
        }
        part += 1;
    }
    all
}

/// Puts the schematic through the checks of its wiring.
pub fn check_wiring(design: &Design) -> Result<Wired, String> {
    let mut insulated = Vec::new();
    for net in &design.nets {
        insulated.push(match net.kind {
            Kind::Low | Kind::Swing | Kind::Battery => true,
            _ => false,
        });
    }
    let mut terminals = Vec::new();
    let mut passes = Vec::new();
    let mut sides = 0;
    for part in &design.parts {
        let device = &design.devices[part.device];
        let mut pin = 0;
        while pin < device.pins.len() {
            let is = &device.pins[pin];
            // Nothing has to speak to a part whose answer nobody reads. Then the pin is an input like any other.
            let role = match is.answers {
                Some(output) if part.nets[output].is_none() => Role::Input,
                _ => is.role,
            };
            terminals.push(Terminal { net: part.nets[pin], role, side: sides + is.side });
            pin += 1;
        }
        sides += device.sides.len();
        if let Some((_, most)) = part.ohms {
            if let (Some(a), Some(b)) = (part.nets[0], part.nets[1]) {
                let through = if most <= SUPPLY {
                    Through::Supply
                } else if most <= SIGNAL {
                    Through::Signal
                } else {
                    Through::Weak
                };
                passes.push(Pass { a, b, through });
            }
        }
    }
    for path in &design.paths {
        let part = &design.parts[path.part];
        if let (Some(a), Some(b)) = (part.nets[path.a], part.nets[path.b]) {
            passes.push(Pass { a, b, through: Through::Supply });
        }
    }
    match wired(Wiring { insulated, terminals, passes }) {
        Ok(wired) => Ok(wired),
        Err(flaw) => Err(explain(flaw, design)),
    }
}

/// Checks that what is a battery is drawn as one. The fuse check follows the current from a battery's own pins and asks a
/// fuse of every battery net, so a battery on nets of another kind, or a battery net with no battery, would slip past it.
pub fn check_batteries(design: &Design) -> Result<(), String> {
    let mut fed = false;
    let mut p = 0;
    while p < design.parts.len() {
        let part = &design.parts[p];
        let device = &design.devices[part.device];
        let mut k = 0;
        while device.battery && k < device.pins.len() {
            let supplies = match device.pins[k].role {
                Role::PowerOut => true,
                _ => false,
            };
            let returns = match device.pins[k].role {
                Role::Return => true,
                _ => false,
            };
            if let (true, Some(net)) = (supplies || returns, part.nets[k]) {
                if !is_battery(design.nets[net].kind) {
                    return Err(format!(
                        "battery: {} is a battery's own pin and {} is a {} net. Its kind has to be battery, so that it gets a fuse",
                        design.pin_name(p, k), design.nets[net].name, kind_name(design.nets[net].kind)
                    ));
                }
                fed = fed || supplies;
            }
            k += 1;
        }
        p += 1;
    }
    for net in &design.nets {
        if is_battery(net.kind) && !fed {
            return Err(format!(
                "battery: {} is a battery net, and no part is a battery. Define the battery, or the connector it plugs into, with battery true",
                net.name
            ));
        }
    }
    Ok(())
}

fn explain(flaw: Flaw, design: &Design) -> String {
    let all = every_pin(design);
    let name = |i: usize| {
        if i < all.len() { design.pin_name(all[i].part, all[i].pin) } else { String::from("a pin") }
    };
    let on = |i: usize| {
        if i < all.len() {
            if let Some(net) = design.parts[all[i].part].nets[all[i].pin] {
                return format!("on {}", design.nets[net].name);
            }
        }
        String::from("left open")
    };
    match flaw {
        Flaw::NoNet(i) => format!("wiring: {} names a net that isn't there", name(i)),
        Flaw::Fight(i, j) => format!("wiring: {} and {} short each other or drive one net against each other, {}", name(j), name(i), on(i)),
        Flaw::Idle(i) => format!("wiring: {} isn't joined to anything inside the part, so leave it open", name(i)),
        Flaw::Alone(i) => format!("wiring: {} is the only pin {}. Leave it open with null, or join it.", name(i), on(i)),
        Flaw::Unset(i) => format!("wiring: {} is an input, {}, and nothing gives it a level", name(i), on(i)),
        Flaw::Unasked(i) => {
            format!("wiring: {} has to be spoken to, and it is {}, where nothing can speak to it", name(i), on(i))
        }
        Flaw::Unfed(i) => format!("wiring: {} takes a supply, and it is {}, which nothing supplies", name(i), on(i)),
        Flaw::Bridged(i, j) => format!(
            "insulation: {} is {} and {} is {}, with nothing insulating them inside the part",
            name(j), on(j), name(i), on(i)
        ),
    }
}

/// The voltages that a net can have, in microvolts.
#[derive(Clone)]
pub struct Reach {
    pub low: i64,
    pub high: i64,
    /// Whether resistors alone set it. Then the proved crate has to agree.
    pub free: bool,
    pub why: String,
}

pub struct Voltages {
    /// For each net, or `None` if nothing says.
    pub nets: Vec<Option<Reach>>,
    /// The pins with limits whose net's voltages, or whose ground's, nobody knows.
    pub unknown: Vec<(usize, usize)>,
    /// How many pins the proved crate compared with their limits.
    pub checked: usize,
}

/// How we know a net's voltages. The numbers are the nets that they follow from.
#[derive(Clone)]
enum Source {
    Stated,
    /// This pin supplies it, so it follows from the pin's ground.
    Supplied(usize, usize, Vec<usize>),
    /// Pins drive it between their ground and their supply, or parts join it to other nets. It stays between these.
    Held(Vec<usize>, String),
    Free,
    Unknown,
}

/// Where voltages are told from: the board's own 0 V, or a net that others stand on.
struct View {
    from: Option<usize>,
    /// The stand itself, which is at 0 V as seen from there.
    zero: Held,
}

impl View {
    fn new(from: Option<usize>) -> View {
        View { from, zero: Held { low: 0, high: 0, why: String::from("the others here are told from it") } }
    }

    /// What was stated for a net, as seen from here.
    fn level<'a>(&'a self, design: &'a Design, net: usize) -> Option<&'a Held> {
        match self.from {
            None => design.nets[net].held.as_ref(),
            Some(from) if from == net => Some(&self.zero),
            Some(from) => {
                for (other, held) in &design.nets[net].seen {
                    if *other == from {
                        return Some(held);
                    }
                }
                None
            }
        }
    }
}

/// A resistor or another part between two nets.
struct Edge {
    a: usize,
    b: usize,
    least: i64,
    most: i64,
    part: usize,
}

fn other(edge: &Edge, net: usize) -> Option<usize> {
    if edge.a == net {
        Some(edge.b)
    } else if edge.b == net {
        Some(edge.a)
    } else {
        None
    }
}

/// Whether a pin puts its net between its ground and its supply. One with a pull inside the part does that too.
fn drives(role: Role) -> bool {
    match role {
        Role::Pulled | Role::Output | Role::Both | Role::TriState | Role::Pulls => true,
        _ => false,
    }
}

/// Whether a part is a capacitor from this net to one that keeps a single voltage. Then it can only slow the net.
fn only_slows(design: &Design, view: &View, part: usize, pin: usize) -> bool {
    let part = &design.parts[part];
    if !design.devices[part.device].capacitor {
        return false;
    }
    if let Some(net) = part.nets[1 - pin] {
        if let Some(held) = view.level(design, net) {
            return held.low == held.high;
        }
    }
    false
}

/// The other nets on the same side of a part as this pin.
fn beside(design: &Design, at: &Where) -> Vec<usize> {
    let part = &design.parts[at.part];
    let pins = &design.devices[part.device].pins;
    let mut found = Vec::new();
    let mut k = 0;
    while k < pins.len() {
        if pins[k].side == pins[at.pin].side && part.nets[k] != part.nets[at.pin] {
            if let Some(net) = part.nets[k] {
                found.push(net);
            }
        }
        k += 1;
    }
    found
}

/// Whether a path of its part joins this pin to another.
fn has_path(design: &Design, at: &Where) -> bool {
    for path in &design.paths {
        if path.part == at.part && (path.a == at.pin || path.b == at.pin) {
            return true;
        }
    }
    false
}

fn and(why: &mut String, what: &str) {
    if why.len() > 0 {
        why.push_str(" and ");
    }
    why.push_str(what);
}

/// Every part on a net counts here. What we don't know the behaviour of makes the net unknown:
/// - An input draws no current.
/// - Pins that drive a net keep it between their rails. But a coil or a capacitor on it can push it past them.
/// - A fuse, a contact or another path joins two nets. The contact may be open, and then the other parts on the net can
///   take it to wherever they lead.
/// - Resistors alone leave a net free, and then the proved crate confirms its limits.
fn source(design: &Design, net: usize, view: &View, pins: &Vec<Where>, paths: &Vec<Edge>) -> Source {
    if view.level(design, net).is_some() {
        return Source::Stated;
    }
    let mut from = Vec::new();
    let mut why = String::new();
    let (mut driven, mut lets_go, mut draws) = (false, true, false);
    let mut others = Vec::new();
    let mut resistors = 0;
    for at in pins {
        let part = &design.parts[at.part];
        if part.nets[at.pin] != Some(net) {
            continue;
        }
        let device = &design.devices[part.device];
        let pin = &device.pins[at.pin];
        let side = &device.sides[pin.side];
        if let Role::PowerOut = pin.role {
            let ground = match side.ground {
                Some(ground) => part.nets[ground],
                None => None,
            };
            if let (Some(ground), true, true) = (ground, pin.least.is_some(), pin.most.is_some()) {
                let mut from = Vec::new();
                from.push(ground);
                return Source::Supplied(at.part, at.pin, from);
            }
            return Source::Unknown;
        }
        if drives(pin.role) {
            let pulls = match pin.role {
                Role::Pulls => true,
                _ => false,
            };
            let mut rails = Vec::new();
            rails.push(side.ground);
            if !pulls {
                rails.push(side.supply);
            }
            for rail in rails {
                match rail {
                    Some(rail) => match part.nets[rail] {
                        Some(rail) => from.push(rail),
                        None => return Source::Unknown,
                    },
                    None => return Source::Unknown,
                }
            }
            if let Role::Output = pin.role {
                lets_go = false;
            }
            driven = true;
            and(&mut why, &design.pin_name(at.part, at.pin));
            continue;
        }
        if part.ohms.is_some() {
            resistors += 1;
            continue;
        }
        match pin.role {
            Role::Input | Role::Asked => {}
            Role::Passive => {
                if !only_slows(design, view, at.part, at.pin) && !has_path(design, at) {
                    let mut beside = beside(design, at);
                    others.append(&mut beside);
                    draws = true;
                }
            }
            _ => draws = true,
        }
    }
    let mut joined = false;
    for edge in paths {
        if let Some(there) = other(edge, net) {
            from.push(there);
            joined = true;
            and(&mut why, &design.parts[edge.part].name);
        }
    }
    if driven {
        if others.len() > 0 {
            return Source::Unknown;
        }
        // A pin that always drives its net leaves the resistors there no say.
        return Source::Held(from, format!("{} {}", if lets_go { "held by" } else { "driven by" }, why));
    }
    if joined {
        from.append(&mut others);
        return Source::Held(from, format!("joined by {}", why));
    }
    if !draws && resistors > 0 { Source::Free } else { Source::Unknown }
}

/// The nets that set a net through resistors. The nets in between are free.
fn round(net: usize, resistors: &Vec<Edge>, sources: &Vec<Source>) -> Vec<usize> {
    let mut found = Vec::new();
    let mut seen = Vec::new();
    seen.push(net);
    let mut at = 0;
    while at < seen.len() {
        let here = seen[at];
        for edge in resistors {
            if let Some(there) = other(edge, here) {
                if !seen.contains(&there) {
                    if let Source::Free = sources[there] {
                        seen.push(there);
                    } else if !found.contains(&there) {
                        found.push(there);
                    }
                }
            }
        }
        at += 1;
    }
    found
}

fn widen(reach: &mut Option<Reach>, low: i64, high: i64) {
    *reach = match reach {
        None => Some(Reach { low, high, free: false, why: String::new() }),
        Some(old) => Some(Reach {
            low: if low < old.low { low } else { old.low },
            high: if high > old.high { high } else { old.high },
            free: false,
            why: String::new(),
        }),
    };
}

/// Adds what is known of these nets, and says whether all of them are.
fn widen_to(reach: &mut Option<Reach>, from: &Vec<usize>, nets: &Vec<Option<Reach>>) -> bool {
    let mut all = true;
    for net in from {
        match &nets[*net] {
            Some(there) => widen(reach, there.low, there.high),
            None => all = false,
        }
    }
    all
}

/// The unit of conductance, as the proved crate counts it.
const ONE: i128 = 1_000_000_000_000_000;

/// Whether more current leaves a net than can enter it, if its voltage were `at`. With `up` false, the other way round.
fn settles(net: usize, at: i64, up: bool, resistors: &Vec<Edge>, nets: &Vec<Option<Reach>>) -> bool {
    let mut against: i128 = 0;
    let mut with: i128 = 0;
    for edge in resistors {
        if let Some(there) = other(edge, net) {
            if let Some(there) = &nets[there] {
                let gap = if up { at - there.high } else { there.low - at };
                if gap > 0 {
                    with += gap as i128 * (ONE / edge.most as i128);
                } else {
                    against += -gap as i128 * ((ONE - 1) / edge.least as i128 + 1);
                }
            }
        }
    }
    against < with
}

/// The closest limit that settles a free net, looking from where its neighbours are.
fn limit(net: usize, up: bool, resistors: &Vec<Edge>, nets: &Vec<Option<Reach>>) -> Option<i64> {
    let mut span: Option<(i64, i64)> = None;
    for edge in resistors {
        if let Some(there) = other(edge, net) {
            if let Some(there) = &nets[there] {
                let value = if up { there.high } else { there.low };
                span = match span {
                    None => Some((value, value)),
                    Some((low, high)) => {
                        Some((if value < low { value } else { low }, if value > high { value } else { high }))
                    }
                };
            }
        }
    }
    let (low, high) = span?;
    // `bad` never settles it, and `good` always does.
    let (mut bad, mut good) = if up { (low, high + 1) } else { (high, low - 1) };
    while bad - good > 1 || good - bad > 1 {
        let middle = bad + (good - bad) / 2;
        if settles(net, middle, up, resistors, nets) {
            good = middle;
        } else {
            bad = middle;
        }
    }
    Some(good)
}

/// Works out the voltages that each net can have. `check` then has the proved crate confirm the free ones.
fn solve(design: &Design, view: &View, resistors: &Vec<Edge>, paths: &Vec<Edge>) -> Vec<Option<Reach>> {
    let pins = every_pin(design);
    let mut sources = Vec::new();
    let mut nets: Vec<Option<Reach>> = Vec::new();
    let mut net = 0;
    while net < design.nets.len() {
        sources.push(source(design, net, view, &pins, paths));
        nets.push(match view.level(design, net) {
            Some(held) => Some(Reach { low: held.low, high: held.high, free: false, why: held.why.clone() }),
            None => None,
        });
        net += 1;
    }
    // Where resistors can take a net that nothing always drives.
    let mut pulled = Vec::new();
    net = 0;
    while net < nets.len() {
        pulled.push(match &sources[net] {
            Source::Held(_, why) if !why.starts_with("driven") => round(net, resistors, &sources),
            _ => Vec::new(),
        });
        net += 1;
    }
    // The nets that something holds. Nets may wait for each other, so this takes what is known so far and checks the
    // rest below. Each round can only widen what the last one found. One that widens past what we can write isn't known.
    let mut lost = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        net = 0;
        while net < nets.len() {
            let mut reach: Option<Reach> = None;
            let why = match &sources[net] {
                Source::Stated | Source::Free | Source::Unknown => {
                    net += 1;
                    continue;
                }
                Source::Supplied(part, pin, from) => {
                    let of = &design.parts[*part];
                    let is = &design.devices[of.device].pins[*pin];
                    if let (Some(ground), Some(least), Some(most)) = (&nets[from[0]], is.least, is.most) {
                        widen(&mut reach, ground.low + least, ground.high + most);
                    }
                    format!("supplied by {}", design.pin_name(*part, *pin))
                }
                Source::Held(from, why) => {
                    let _ = widen_to(&mut reach, from, &nets);
                    let _ = widen_to(&mut reach, &pulled[net], &nets);
                    why.clone()
                }
            };
            if let Some(reach) = &reach {
                let same = match &nets[net] {
                    Some(old) => old.low == reach.low && old.high == reach.high,
                    None => false,
                };
                if reach.low < LEAST_VOLTS || reach.high > MOST_VOLTS {
                    if !lost.contains(&net) {
                        lost.push(net);
                    }
                } else if !same {
                    nets[net] = Some(Reach { low: reach.low, high: reach.high, free: false, why });
                    changed = true;
                }
            }
            net += 1;
        }
    }
    for net in &lost {
        nets[*net] = None;
    }
    // A net isn't known if one that it follows from isn't.
    changed = true;
    while changed {
        changed = false;
        net = 0;
        while net < nets.len() {
            let mut nothing = None;
            let whole = match &sources[net] {
                Source::Supplied(_, _, from) => widen_to(&mut nothing, from, &nets),
                Source::Held(from, _) => {
                    widen_to(&mut nothing, from, &nets) && widen_to(&mut nothing, &pulled[net], &nets)
                }
                _ => true,
            };
            if nets[net].is_some() && !whole {
                nets[net] = None;
                changed = true;
            }
            net += 1;
        }
    }
    // The nets between resistors. Their limits start at the closest net round them, and move out until all settle.
    let mut free = Vec::new();
    net = 0;
    while net < nets.len() {
        if let Source::Free = sources[net] {
            let mut reach = None;
            let from = round(net, resistors, &sources);
            if from.len() > 0 && widen_to(&mut reach, &from, &nets) {
                free.push((net, reach));
            }
        }
        net += 1;
    }
    for (net, reach) in &free {
        if let Some(reach) = reach {
            // The other way round: the upper limit starts low.
            nets[*net] = Some(Reach { low: reach.high, high: reach.low, free: true, why: String::new() });
        }
    }
    let mut round_of = 0;
    let mut moved = free.len() > 0;
    while moved && round_of < 100_000 {
        moved = false;
        for (net, _) in &free {
            let high = limit(*net, true, resistors, &nets);
            let low = limit(*net, false, resistors, &nets);
            if let (Some(high), Some(low), Some(old)) = (high, low, &nets[*net]) {
                let high = if high > old.high { high } else { old.high };
                let low = if low < old.low { low } else { old.low };
                if high != old.high || low != old.low {
                    nets[*net] = Some(Reach { low, high, free: true, why: String::new() });
                    moved = true;
                }
            }
        }
        round_of += 1;
    }
    for (net, _) in &free {
        let mut why = String::from("set by");
        for edge in resistors {
            if other(edge, *net).is_some() {
                why.push(' ');
                why.push_str(&design.parts[edge.part].name);
            }
        }
        if let Some(old) = &nets[*net] {
            let (low, high) = (old.low, old.high);
            nets[*net] = if moved { None } else { Some(Reach { low, high, free: true, why }) };
        }
    }
    nets
}

/// The proved crate counts microvolts from -1000 V.
fn above(value: i64) -> u32 {
    let up = value - LEAST_VOLTS;
    if up < 0 {
        0
    } else if up > u32::MAX as i64 {
        u32::MAX
    } else {
        up as u32
    }
}

/// A hot net may lie close to neutral, so it has to stay within 60 V of it. One that stands on the live line is live.
fn near_neutral(design: &Design, nets: &Vec<Option<Reach>>) -> Result<(), String> {
    const NEAR: i64 = 60_000_000;
    let mut n = 0;
    while n < nets.len() {
        let mut h = 0;
        while h < nets.len() {
            if let (Kind::Neutral, Kind::Hot, Some(neutral), Some(hot)) =
                (design.nets[n].kind, design.nets[h].kind, &nets[n], &nets[h])
            {
                if hot.high - neutral.low > NEAR || neutral.high - hot.low > NEAR {
                    return Err(format!(
                        "voltage: {} is hot, so it has to stay within 60 V of neutral, and it can be {} to {} V while {} is {} to {} V. If it stands on the live line, its kind is live",
                        design.nets[h].name, volts(hot.low), volts(hot.high), design.nets[n].name,
                        volts(neutral.low), volts(neutral.high)
                    ));
                }
            }
            h += 1;
        }
        n += 1;
    }
    Ok(())
}

/// Battery nets may lie as close as low voltage does, so no two of them are more than 60 V apart.
fn near_battery(design: &Design, nets: &Vec<Option<Reach>>) -> Result<(), String> {
    const NEAR: i64 = 60_000_000;
    let mut a = 0;
    while a < nets.len() {
        let mut b = 0;
        while b < nets.len() {
            if is_battery(design.nets[a].kind) && is_battery(design.nets[b].kind) {
                match (&nets[a], &nets[b]) {
                    (Some(one), Some(two)) if one.high - two.low > NEAR => {
                        return Err(format!(
                            "voltage: {} and {} are battery nets, so they have to stay within 60 V of each other, and {} can be {} V while {} is {} V",
                            design.nets[a].name, design.nets[b].name, design.nets[a].name, volts(one.high), design.nets[b].name, volts(two.low)
                        ));
                    }
                    (None, _) => {
                        return Err(format!(
                            "voltage: nothing says what voltages {} can have, and a battery net has to stay within 60 V. Use set_level",
                            design.nets[a].name
                        ));
                    }
                    _ => {}
                }
            }
            b += 1;
        }
        a += 1;
    }
    Ok(())
}

/// The voltages of every net as seen from one place.
struct Seen {
    view: View,
    resistors: Vec<Edge>,
    nets: Vec<Option<Reach>>,
}

/// Finds the voltages of every net, and has the proved crate compare each pin's with its limits.
///
/// The voltage between a pin and its ground is the same from wherever it is told. So a pin passes if its limits hold in
/// any one view. Two nets that move together, such as the two ends of a bridge, look far apart from the board's 0 V.
pub fn check_voltages(design: &Design) -> Result<Voltages, String> {
    one_tie(design)?;
    let mut views = Vec::new();
    views.push(look(design, None));
    let mut net = 0;
    while net < design.nets.len() {
        if design.is_stand(net) {
            views.push(look(design, Some(net)));
        }
        net += 1;
    }
    near_neutral(design, &views[0].nets)?;
    near_battery(design, &views[0].nets)?;
    let mut pins: Vec<Vec<Where>> = Vec::new();
    for seen in &views {
        if let Some(on) = seen.view.from {
            near_stand(design, on, &seen.nets)?;
        }
        pins.push(Vec::new());
    }
    let mut unknown = Vec::new();
    for at in every_pin(design) {
        let Some((net, ground)) = limited(design, &at)? else {
            continue;
        };
        let stand = design.stand(ground);
        let mut home = 0;
        while home < views.len() && views[home].view.from != stand {
            home += 1;
        }
        if home == views.len() {
            home = 0;
        }
        let pin = &design.devices[design.parts[at.part].device].pins[at.pin];
        // A pin that supplies its net sets its voltage, unless somebody stated another.
        if let (Role::PowerOut, None) = (pin.role, views[home].view.level(design, net)) {
            continue;
        }
        let mut best = None;
        let mut k = 0;
        while k < views.len() {
            // Its ground's own view comes first, and then the others in order.
            let v = if k == 0 { home } else if k <= home { k - 1 } else { k };
            if let (Some(there), Some(zero)) = (&views[v].nets[net], &views[v].nets[ground]) {
                let low = match pin.least {
                    Some(least) => there.low - zero.high >= least,
                    None => true,
                };
                let high = match pin.most {
                    Some(most) => there.high - zero.low <= most,
                    None => true,
                };
                if low && high {
                    best = Some(v);
                    break;
                }
                if best.is_none() {
                    best = Some(v);
                }
            }
            k += 1;
        }
        match best {
            Some(v) => pins[v].push(at),
            None => unknown.push((at.part, at.pin)),
        }
    }
    let mut checked = 0;
    let mut k = 0;
    while k < views.len() {
        compare(design, &views[k], &pins[k])?;
        checked += pins[k].len();
        k += 1;
    }
    let mut nets = views[0].nets.clone();
    for seen in &views {
        if seen.view.from.is_none() {
            continue;
        }
        // Each net's voltages are told in its own view.
        let mut k = 0;
        while k < design.nets.len() {
            if design.nets[k].stands_on == seen.view.from {
                nets[k] = seen.nets[k].clone();
            }
            k += 1;
        }
    }
    Ok(Voltages { nets, unknown, checked })
}

/// The net of a pin with limits, and the net that they are told from. `None` if it has none or is open.
fn limited(design: &Design, at: &Where) -> Result<Option<(usize, usize)>, String> {
    let of = &design.parts[at.part];
    let device = &design.devices[of.device];
    let pin = &device.pins[at.pin];
    let Some(net) = of.nets[at.pin] else {
        return Ok(None);
    };
    if pin.least.is_none() && pin.most.is_none() {
        return Ok(None);
    }
    let ground = match device.sides[pin.side].ground {
        Some(ground) => of.nets[ground],
        None => None,
    };
    match ground {
        Some(ground) => Ok(Some((net, ground))),
        None => Err(format!("voltage: {} has limits, and its ground is open", design.pin_name(at.part, at.pin))),
    }
}

/// What stands on a net joins it at one part only, if at all. With two, a large current could go through there.
fn one_tie(design: &Design) -> Result<(), String> {
    let mut first: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while at < design.parts.len() {
        if design.is_tie(at) {
            let part = &design.parts[at];
            if let (Some(a), Some(b)) = (part.nets[0], part.nets[1]) {
                let on = if design.nets[a].stands_on == Some(b) { b } else { a };
                let small = match part.ohms {
                    Some((least, _)) => least < 1_000_000,
                    None => false,
                };
                if small {
                    for (other, net) in &first {
                        if *net == on {
                            return Err(format!(
                                "current: {} and {} both join {} to what stands on it, so a large current could go through",
                                design.parts[*other].name, part.name, design.nets[on].name
                            ));
                        }
                    }
                    first.push((at, on));
                }
            }
        }
        at += 1;
    }
    Ok(())
}

/// What stands on a net stays within 60 V of it, since its copper may lie close to it.
fn near_stand(design: &Design, on: usize, nets: &Vec<Option<Reach>>) -> Result<(), String> {
    const NEAR: i64 = 60_000_000;
    let mut net = 0;
    while net < nets.len() {
        if design.nets[net].stands_on == Some(on) {
            match &nets[net] {
                Some(reach) if reach.high <= NEAR && reach.low >= -NEAR => {}
                Some(reach) => {
                    return Err(format!(
                        "voltage: {} stands on {}, so it has to stay within 60 V of it, and it can be {} to {} V from there",
                        design.nets[net].name, design.nets[on].name, volts(reach.low), volts(reach.high)
                    ));
                }
                None => {
                    return Err(format!(
                        "voltage: {} stands on {}, and nothing says what its voltage is from there. Use set_level",
                        design.nets[net].name, design.nets[on].name
                    ));
                }
            }
        }
        net += 1;
    }
    Ok(())
}

/// Finds the voltages as seen from one net, or from the board's 0 V.
fn look(design: &Design, from: Option<usize>) -> Seen {
    let view = View::new(from);
    let mut resistors = Vec::new();
    let mut part = 0;
    while part < design.parts.len() {
        let of = &design.parts[part];
        if let Some((least, most)) = of.ohms {
            if let (Some(a), Some(b)) = (of.nets[0], of.nets[1]) {
                resistors.push(Edge { a, b, least, most, part });
            }
        }
        part += 1;
    }
    let mut paths = Vec::new();
    for path in &design.paths {
        let of = &design.parts[path.part];
        if let (Some(a), Some(b)) = (of.nets[path.a], of.nets[path.b]) {
            paths.push(Edge { a, b, least: 0, most: 0, part: path.part });
        }
    }
    let nets = solve(design, &view, &resistors, &paths);
    Seen { view, resistors, nets }
}

/// Has the proved crate compare these pins with their limits in one view.
fn compare(design: &Design, seen: &Seen, pins: &Vec<Where>) -> Result<(), String> {
    let (resistors, nets) = (&seen.resistors, &seen.nets);
    let mut levels = Vec::new();
    for net in nets {
        levels.push(match net {
            Some(reach) => Level { low: above(reach.low), high: above(reach.high), held: !reach.free, feed: 0 },
            // Nothing is known, so nothing is claimed.
            None => Level { low: 0, high: u32::MAX, held: true, feed: 0 },
        });
    }
    let mut plain = Vec::new();
    for edge in resistors {
        plain.push(Resistor { a: edge.a, b: edge.b, least: edge.least as u64, most: edge.most as u64 });
    }
    let mut ratings = Vec::new();
    for at in pins {
        let Some((net, ground)) = limited(design, at)? else {
            continue;
        };
        let pin = &design.devices[design.parts[at.part].device].pins[at.pin];
        ratings.push(Rating {
            net,
            ground,
            low: above(match pin.least {
                Some(least) => least,
                None => LEAST_VOLTS,
            }),
            high: above(match pin.most {
                Some(most) => most,
                None => MOST_VOLTS,
            }),
        });
    }
    match in_range(&levels, &plain, &ratings) {
        Ok(()) => Ok(()),
        Err(strain) => Err(match strain {
            Strain::BadResistor(k) => format!("voltage: resistor {} can't be checked", k + 1),
            Strain::Unproved(net) => {
                let name = if net < design.nets.len() { design.nets[net].name.as_str() } else { "a net" };
                format!("voltage: the limits of {} don't follow from its resistors, which is a fault of this tool", name)
            }
            Strain::TooLow(k) => strained(design, nets, &ratings, pins, k, false),
            Strain::TooHigh(k) => strained(design, nets, &ratings, pins, k, true),
        }),
    }
}

fn strained(
    design: &Design,
    nets: &Vec<Option<Reach>>,
    ratings: &Vec<Rating>,
    rated: &Vec<Where>,
    k: usize,
    high: bool,
) -> String {
    if k >= ratings.len() || k >= rated.len() {
        return String::from("voltage: a pin is past its limits");
    }
    let (at, rating) = (&rated[k], &ratings[k]);
    let name = design.pin_name(at.part, at.pin);
    let device = &design.devices[design.parts[at.part].device];
    let pin = &device.pins[at.pin];
    if let (Some(net), Some(ground)) = (&nets[rating.net], &nets[rating.ground]) {
        let (is, word, takes) = if high {
            (net.high - ground.low, "at most", pin.most)
        } else {
            (net.low - ground.high, "at least", pin.least)
        };
        let takes = match takes {
            Some(takes) => volts(takes),
            None => String::from("?"),
        };
        return format!(
            "voltage: {} can see {} V on {}, and it takes {} {} V ({})",
            name, volts(is), design.nets[rating.net].name, word, takes, net.why
        );
    }
    format!("voltage: {} is past its limits", name)
}
