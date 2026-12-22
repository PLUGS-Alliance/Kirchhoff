//! The board as it is edited, and its translation into the plain numbers that the proved `board` crate checks.

use board::{Fault, Flat, Fuse, Item, Kind, Link, Pin, Rect, Slant};
use circuit::Role;

/// The least and the greatest voltage that this tool can write, in microvolts.
pub const LEAST_VOLTS: i64 = -1_000_000_000;
pub const MOST_VOLTS: i64 = 3_000_000_000;

/// One pin of a device, by the number that its package has beside it.
#[derive(Clone)]
pub struct DevicePin {
    pub number: String,
    pub name: String,
    pub role: Role,
    /// For a pin that has to be spoken to, the output that stays silent until then.
    pub answers: Option<usize>,
    /// The place of its side in the device's `sides`.
    pub side: usize,
    /// For a pin that supplies its net, what it holds the net at. For any other pin, what it can take.
    /// Both are in microvolts from the side's ground pin.
    pub least: Option<i64>,
    pub most: Option<i64>,
}

/// Pins that aren't insulated from each other inside the device. An optocoupler has two sides.
#[derive(Clone)]
pub struct Side {
    pub name: String,
    pub ground: Option<usize>,
    pub supply: Option<usize>,
}

/// One chip in one package, as a datasheet gives it. Its pin numbers are the pad numbers of its footprint.
#[derive(Clone)]
pub struct Device {
    pub name: String,
    /// Where the pinout was read.
    pub source: String,
    pub sides: Vec<Side>,
    pub pins: Vec<DevicePin>,
    /// Whether it passes no steady current.
    pub capacitor: bool,
    /// Whether it is a battery, or the connector that one plugs into. Its supply and its return are on battery nets.
    pub battery: bool,
}

/// Lengths and places here are whole nanometres. A footprint's are measured from its origin, so they can be negative.
#[derive(Clone)]
pub struct Pad {
    pub pin: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    /// The radius of its corners: 0 for a rectangle, and half the lesser side for a round or oval pad.
    pub radius: i64,
    /// The hole, or 0 for a pad on the front alone.
    pub drill: i64,
}

#[derive(Clone)]
pub struct Footprint {
    pub name: String,
    pub pads: Vec<Pad>,
    /// The part's outline, for the drawing.
    pub body: Option<(i64, i64, i64, i64)>,
}

/// What holds a net between two voltages, in microvolts.
#[derive(Clone)]
pub struct Held {
    pub low: i64,
    pub high: i64,
    pub why: String,
}

#[derive(Clone)]
pub struct Net {
    pub name: String,
    pub kind: Kind,
    pub held: Option<Held>,
    /// The net that this one stands on, if that moves against the board's 0 V. It then stays within 60 V of it, and its
    /// own level is told from there.
    pub stands_on: Option<usize>,
    /// What this net's voltage is from a net that others stand on: the two nets' places and the level.
    pub seen: Vec<(usize, Held)>,
    /// A steady current in milliamperes that something other than the mains drives through it, and where that is from.
    pub stated: Option<(u32, String)>,
}

#[derive(Clone)]
pub struct Place {
    pub x: i64,
    pub y: i64,
    /// Quarter turns, anticlockwise as KiCad counts them.
    pub turns: u8,
}

#[derive(Clone)]
pub struct Part {
    pub name: String,
    pub device: usize,
    pub footprint: Option<usize>,
    pub value: String,
    /// The least and the greatest resistance, in milliohms, for a resistor.
    pub ohms: Option<(i64, i64)>,
    /// The net of each of the device's pins, or `None` for a pin that is left open on purpose.
    pub nets: Vec<Option<usize>>,
    pub place: Option<Place>,
}

/// Two pins of one part that it joins, such as a fuse, a relay's contact, a shunt or an inductor. What is on one is on the
/// other. A load isn't one, since it uses a supply and doesn't pass it on.
#[derive(Clone)]
pub struct Path {
    pub part: usize,
    pub a: usize,
    pub b: usize,
    /// The fuse's rating, or `None` if this isn't a fuse.
    pub milliamps: Option<u32>,
}

#[derive(Clone)]
pub enum Shape {
    Plate { x0: i64, y0: i64, x1: i64, y1: i64, back: bool },
    Track { x0: i64, y0: i64, x1: i64, y1: i64, width: i64, back: bool },
    Via { x: i64, y: i64, size: i64, drill: i64 },
}

/// What a piece of copper belongs to.
#[derive(Clone)]
pub enum On {
    Net(usize),
    /// A pin of a part that is left open, such as a relay's unused contact with two pads. If the pin goes on a net
    /// later, its copper goes with it.
    Pin(usize, usize),
}

#[derive(Clone)]
pub struct Copper {
    pub id: String,
    pub on: On,
    pub shape: Shape,
}

#[derive(Clone)]
pub struct Design {
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub nets: Vec<Net>,
    pub devices: Vec<Device>,
    pub footprints: Vec<Footprint>,
    pub parts: Vec<Part>,
    pub paths: Vec<Path>,
    pub copper: Vec<Copper>,
    /// How many pieces of copper there have ever been, so that no id comes back.
    pub made: u32,
}

/// A pad where it lies on the board.
pub struct Placed {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

/// What each number in a `Flat` was called.
pub struct Names {
    pub items: Vec<String>,
    pub pins: Vec<String>,
    pub nets: Vec<String>,
    /// The nets that a battery is joined to, and the net of each item.
    pub batteries: Vec<usize>,
    pub on: Vec<usize>,
}

/// A 45 degree track is checked as a row of pieces, each at most this long along x. Where a corner faces the side of such
/// a track, the proved check can ask for up to 0.035 mm more than the rule does, and never for less. Shorter pieces would
/// make that smaller.
const STEP: i64 = 50_000;

/// A resistor of at least this many milliohms passes too little current to count for a fuse: 0.2 A at 187 V.
const SMALL: i64 = 1_000_000;

pub fn turn(x: i64, y: i64, turns: u8) -> (i64, i64) {
    match turns {
        0 => (x, y),
        1 => (y, -x),
        2 => (-x, -y),
        _ => (-y, x),
    }
}

pub fn placed(pad: &Pad, place: &Place) -> Placed {
    let (dx, dy) = turn(pad.x, pad.y, place.turns);
    let (w, h) = if place.turns % 2 == 0 { (pad.w, pad.h) } else { (pad.h, pad.w) };
    Placed { x: place.x + dx, y: place.y + dy, w, h }
}

pub fn order(a: i64, b: i64) -> (i64, i64) {
    if a < b { (a, b) } else { (b, a) }
}

/// A box on the board, or why there is none.
fn rect(x0: i64, y0: i64, x1: i64, y1: i64) -> Result<Rect, String> {
    if x0 < 0 || y0 < 0 || x1 > 1_000_000_000 || y1 > 1_000_000_000 {
        return Err(String::from("off the board"));
    }
    match Rect::new(x0 as u32, y0 as u32, x1 as u32, y1 as u32) {
        Some(rect) => Ok(rect),
        None => Err(String::from("inside out")),
    }
}

/// A box at 45 degrees on the board, from the least and the greatest of x + y and of x - y.
fn slant(p0: i64, p1: i64, q0: i64, q1: i64) -> Result<Slant, String> {
    let (q0, q1) = (q0 + 1_000_000_000, q1 + 1_000_000_000);
    if p0 < 0 || q0 < 0 || p1 > 2_000_000_000 || q1 > 2_000_000_000 {
        return Err(String::from("off the board"));
    }
    match Slant::new(p0 as u32, p1 as u32, q0 as u32, q1 as u32) {
        Some(slant) => Ok(slant),
        None => Err(String::from("inside out")),
    }
}

/// The smallest box at 45 degrees round a box, which adds nothing to what the box says.
fn around(core: &Rect) -> Result<Slant, String> {
    let (x0, y0, x1, y1) = (core.x0 as i64, core.y0 as i64, core.x1 as i64, core.y1 as i64);
    slant(x0 + y0, x1 + y1, x0 - y1, x1 - y0)
}

/// A piece of copper as the proved crate takes it: all within `radius` of a point in both `core` and `slant`, and
/// covering `inner`.
struct Form {
    core: Rect,
    slant: Slant,
    radius: u32,
    inner: Rect,
}

/// A pad or a via. A corner of a box can stand 0.3 of the radius inside a rounded corner, since 1 - 0.7071 is less.
fn form(x: i64, y: i64, w: i64, h: i64, radius: i64) -> Result<Form, String> {
    // An odd size is rounded up outside and down inside.
    let (right, down) = ((w + 1) / 2 - radius, (h + 1) / 2 - radius);
    let core = rect(x - right, y - down, x + right, y + down)?;
    let off = if radius == 0 { 0 } else { radius * 3 / 10 + 1 };
    let inner = rect(x - w / 2 + off, y - h / 2 + off, x + w / 2 - off, y + h / 2 - off)?;
    Ok(Form { core, slant: around(&core)?, radius: radius as u32, inner })
}

fn plate(x0: i64, y0: i64, x1: i64, y1: i64) -> Result<Form, String> {
    let whole = rect(x0, y0, x1, y1)?;
    Ok(Form { core: whole, slant: around(&whole)?, radius: 0, inner: whole })
}

/// A track's core is the line down its middle.
fn track(x0: i64, y0: i64, x1: i64, y1: i64, width: i64) -> Result<Vec<Form>, String> {
    let half = width / 2;
    let mut forms = Vec::new();
    if x0 == x1 || y0 == y1 {
        let ((left, right), (top, bottom)) = (order(x0, x1), order(y0, y1));
        let core = rect(left, top, right, bottom)?;
        let inner = if y0 == y1 {
            rect(left, top - half, right, bottom + half)?
        } else {
            rect(left - half, top, right + half, bottom)?
        };
        forms.push(Form { core, slant: around(&core)?, radius: half as u32, inner });
        return Ok(forms);
    }
    // At 45 degrees, each piece's core is the box round its part of the line, and its slant is the line itself. The disc
    // round the part's middle covers the inner box.
    let (across, down) = (x1 - x0, y1 - y0);
    let long = if across < 0 { -across } else { across };
    let pieces = (long + STEP - 1) / STEP;
    let reach = half * 7 / 10;
    let mut i = 0;
    while i < pieces {
        let (ax, ay) = (x0 + across * i / pieces, y0 + down * i / pieces);
        let (bx, by) = (x0 + across * (i + 1) / pieces, y0 + down * (i + 1) / pieces);
        let ((left, right), (top, bottom)) = (order(ax, bx), order(ay, by));
        let core = rect(left, top, right, bottom)?;
        let (x, y) = ((ax + bx) / 2, (ay + by) / 2);
        let inner = rect(x - reach, y - reach, x + reach, y + reach)?;
        // Along the line, either x - y or x + y stays the same.
        let slant = if (across < 0) == (down < 0) {
            slant(left + top, right + bottom, x0 - y0, x0 - y0)?
        } else {
            slant(x0 + y0, x0 + y0, left - bottom, right - top)?
        };
        forms.push(Form { core, slant, radius: half as u32, inner });
        i += 1;
    }
    Ok(forms)
}

fn named(what: &str, fault: String) -> String {
    format!("{} is {}", what, fault)
}

impl Device {
    /// The pin with this number, or if there is none, the only pin with this name.
    pub fn pin(&self, text: &str) -> Result<usize, String> {
        let found = self.pins_of(text);
        match found.len() {
            0 => Err(format!("{} has no pin {}", self.name, text)),
            1 => Ok(found[0]),
            _ => Err(format!("{} has {} pins named {}, so give a number", self.name, found.len(), text)),
        }
    }

    /// The pin with this number, or if there is none, every pin with this name.
    pub fn pins_of(&self, text: &str) -> Vec<usize> {
        let mut found = Vec::new();
        let mut i = 0;
        while i < self.pins.len() {
            if self.pins[i].number.as_str() == text {
                found.push(i);
                return found;
            }
            i += 1;
        }
        i = 0;
        while i < self.pins.len() {
            if self.pins[i].name.as_str() == text {
                found.push(i);
            }
            i += 1;
        }
        found
    }
}

impl Design {
    pub fn net(&self, name: &str) -> Result<usize, String> {
        let mut i = 0;
        while i < self.nets.len() {
            if self.nets[i].name.as_str() == name {
                return Ok(i);
            }
            i += 1;
        }
        Err(format!("there is no net {}", name))
    }

    pub fn part(&self, name: &str) -> Result<usize, String> {
        let mut i = 0;
        while i < self.parts.len() {
            if self.parts[i].name.as_str() == name {
                return Ok(i);
            }
            i += 1;
        }
        Err(format!("there is no part {}", name))
    }

    pub fn device(&self, name: &str) -> Result<usize, String> {
        let mut i = 0;
        while i < self.devices.len() {
            if self.devices[i].name.as_str() == name {
                return Ok(i);
            }
            i += 1;
        }
        Err(format!("there is no device {}", name))
    }

    pub fn footprint(&self, name: &str) -> Result<usize, String> {
        let mut i = 0;
        while i < self.footprints.len() {
            if self.footprints[i].name.as_str() == name {
                return Ok(i);
            }
            i += 1;
        }
        Err(format!("there is no footprint {}", name))
    }

    /// A pin as people write it, such as `U1.3 (GND)`.
    pub fn pin_name(&self, part: usize, pin: usize) -> String {
        let is = &self.devices[self.parts[part].device].pins[pin];
        if is.name == is.number {
            return format!("{}.{}", self.parts[part].name, is.number);
        }
        format!("{}.{} ({})", self.parts[part].name, is.number, is.name)
    }

    /// The name of the net that an open pin has to itself. No net of the schematic can have a bracket in its name.
    pub fn open_name(&self, part: usize, pin: usize) -> String {
        let number = &self.devices[self.parts[part].device].pins[pin].number;
        format!("unconnected-({}-Pad{})", self.parts[part].name, number)
    }

    /// The kind of an open pin. A switch can join an open contact to any other pin on its side, so it counts as the one
    /// closest to live, or as a contact if all of them are live. A chip's own input or output stays near its ground.
    pub fn open_kind(&self, part: usize, pin: usize) -> Kind {
        let part = &self.parts[part];
        let device = &self.devices[part.device];
        let pins = &device.pins;
        let near = match pins[pin].role {
            Role::Passive | Role::Pulls => None,
            _ => device.sides[pins[pin].side].ground,
        };
        if let Some(ground) = near {
            if let Some(net) = part.nets[ground] {
                match self.nets[net].kind {
                    Kind::Neutral | Kind::Hot => return Kind::Hot,
                    Kind::Low | Kind::Battery => return Kind::Low,
                    Kind::Riding => return Kind::Riding,
                    _ => {}
                }
                if self.is_stand(net) {
                    return Kind::Riding;
                }
            }
        }
        let mut found = None;
        let mut mixed = false;
        let mut i = 0;
        while i < pins.len() {
            if pins[i].side == pins[pin].side {
                if let Some(net) = part.nets[i] {
                    let kind = self.nets[net].kind;
                    let closer = match found {
                        None => true,
                        Some(old) => {
                            mixed = mixed || danger(old) != danger(kind);
                            danger(old) < danger(kind)
                        }
                    };
                    if closer {
                        found = Some(kind);
                    }
                }
            }
            i += 1;
        }
        match found {
            None => Kind::Divided,
            Some(Kind::Neutral) => Kind::Hot,
            Some(Kind::Live) if !mixed => Kind::Contact,
            // An open pin's copper leads nowhere, so no fuse has to size it.
            Some(Kind::Battery) => Kind::Low,
            Some(kind) => kind,
        }
    }

    /// Whether some net stands on this one.
    pub fn is_stand(&self, net: usize) -> bool {
        for other in &self.nets {
            if other.stands_on == Some(net) {
                return true;
            }
        }
        false
    }

    /// The net that this one's voltages are told from, if it stands on one or is one.
    pub fn stand(&self, net: usize) -> Option<usize> {
        match self.nets[net].stands_on {
            Some(on) => Some(on),
            None if self.is_stand(net) => Some(net),
            None => None,
        }
    }

    /// The stand of an open pin, which is its chip's ground's.
    pub fn open_stand(&self, part: usize, pin: usize) -> Option<usize> {
        let part = &self.parts[part];
        let device = &self.devices[part.device];
        match device.sides[device.pins[pin].side].ground {
            Some(ground) => match part.nets[ground] {
                Some(net) => self.stand(net),
                None => None,
            },
            None => None,
        }
    }

    /// The net that a piece of copper is on, or `None` if it is on an open pin.
    pub fn net_of(&self, on: &On) -> Option<usize> {
        match on {
            On::Net(net) => Some(*net),
            On::Pin(part, pin) => self.parts[*part].nets[*pin],
        }
    }

    pub fn name_of(&self, on: &On) -> String {
        match (self.net_of(on), on) {
            (Some(net), _) => self.nets[net].name.clone(),
            (None, On::Pin(part, pin)) => self.open_name(*part, *pin),
            (None, On::Net(_)) => String::from("an unknown net"),
        }
    }

    pub fn kind_of(&self, on: &On) -> Kind {
        match (self.net_of(on), on) {
            (Some(net), _) => self.nets[net].kind,
            (None, On::Pin(part, pin)) => self.open_kind(*part, *pin),
            (None, On::Net(_)) => Kind::Live,
        }
    }

    /// The net with this name, or the open pin whose own net has it.
    pub fn on(&self, name: &str) -> Result<On, String> {
        let mut p = 0;
        while p < self.parts.len() {
            let mut k = 0;
            while k < self.parts[p].nets.len() {
                if self.parts[p].nets[k].is_none() && self.open_name(p, k).as_str() == name {
                    return Ok(On::Pin(p, k));
                }
                k += 1;
            }
            p += 1;
        }
        Ok(On::Net(self.net(name)?))
    }

    /// The numbers that the proved crate checks. Nothing here is proved, so `tests/` compares them with what KiCad
    /// reads back from the exported board.
    pub fn flat(&self) -> Result<(Flat, Names), String> {
        let mut kinds = Vec::new();
        let mut names = Names { items: Vec::new(), pins: Vec::new(), nets: Vec::new(), batteries: Vec::new(), on: Vec::new() };
        let mut stands: Vec<usize> = Vec::new();
        let mut stated: Vec<u32> = Vec::new();
        let number = |stand: Option<usize>| match stand {
            Some(net) => net + 1,
            None => 0,
        };
        let mut n = 0;
        for net in &self.nets {
            kinds.push(net.kind);
            if is_battery(net.kind) {
                names.batteries.push(n);
            }
            names.nets.push(net.name.clone());
            stands.push(number(self.stand(n)));
            stated.push(match &net.stated {
                Some((milliamps, _)) => *milliamps,
                None => 0,
            });
            n += 1;
        }
        let mut pins = Vec::new();
        let mut items = Vec::new();
        let mut starts = Vec::new();
        let mut p = 0;
        while p < self.parts.len() {
            let part = &self.parts[p];
            let device = &self.devices[part.device];
            let start = pins.len();
            starts.push(start);
            let mut k = 0;
            while k < device.pins.len() {
                let net = match part.nets[k] {
                    Some(net) => net,
                    None => {
                        let kind = self.open_kind(p, k);
                        let near = match kind {
                            Kind::Riding => self.open_stand(p, k),
                            _ => None,
                        };
                        kinds.push(kind);
                        stands.push(number(near));
                        stated.push(0);
                        names.nets.push(self.open_name(p, k));
                        kinds.len() - 1
                    }
                };
                pins.push(Pin { net });
                names.pins.push(self.pin_name(p, k));
                k += 1;
            }
            if let (Some(place), Some(footprint)) = (&part.place, part.footprint) {
                for pad in &self.footprints[footprint].pads {
                    let mut k = 0;
                    while k < device.pins.len() && device.pins[k].number != pad.pin {
                        k += 1;
                    }
                    if k == device.pins.len() {
                        return Err(format!("{} has no pin {}", device.name, pad.pin));
                    }
                    let name = &names.pins[start + k];
                    let at = placed(pad, place);
                    let it = match form(at.x, at.y, at.w, at.h, pad.radius) {
                        Ok(it) => it,
                        Err(fault) => return Err(named(name, fault)),
                    };
                    items.push(Item {
                        net: pins[start + k].net,
                        pin: start + k + 1,
                        front: true,
                        back: pad.drill > 0,
                        core: it.core,
                        slant: it.slant,
                        radius: it.radius,
                        inner: it.inner,
                    });
                    let title = format!("pad {}", name);
                    names.items.push(title);
                    names.on.push(pins[start + k].net);
                }
            }
            p += 1;
        }
        for copper in &self.copper {
            let (forms, front, back) = match &copper.shape {
                Shape::Plate { x0, y0, x1, y1, back } => (one(plate(*x0, *y0, *x1, *y1)), !*back, *back),
                Shape::Track { x0, y0, x1, y1, width, back } => (track(*x0, *y0, *x1, *y1, *width), !*back, *back),
                Shape::Via { x, y, size, drill: _ } => (one(form(*x, *y, *size, *size, *size / 2)), true, true),
            };
            let forms = match forms {
                Ok(forms) => forms,
                Err(fault) => return Err(named(&copper.id, fault)),
            };
            let net = match copper.on {
                On::Net(net) => net,
                On::Pin(part, pin) => pins[starts[part] + pin].net,
            };
            for it in &forms {
                items.push(Item {
                    net,
                    pin: 0,
                    front,
                    back,
                    core: it.core,
                    slant: it.slant,
                    radius: it.radius,
                    inner: it.inner,
                });
                names.items.push(format!("{} on {}", copper.id, names.nets[net]));
                names.on.push(net);
            }
        }
        let mut fuses = Vec::new();
        for path in &self.paths {
            let part = &self.parts[path.part];
            if let (Some(a), Some(b), Some(milliamps)) = (part.nets[path.a], part.nets[path.b], path.milliamps) {
                fuses.push(Fuse { a, b, milliamps });
            }
        }
        let mut currents = Currents { links: Vec::new(), sources: Vec::new(), returns: Vec::new() };
        p = 0;
        while p < self.parts.len() {
            self.currents(p, &mut currents);
            p += 1;
        }
        if self.width > 1_000_000_000 || self.height > 1_000_000_000 || self.width < 0 || self.height < 0 {
            return Err(String::from("a board can be at most 1000 mm wide and high"));
        }
        let flat = Flat {
            width: self.width as u32,
            height: self.height as u32,
            nets: kinds,
            stands,
            stated,
            pins,
            fuses,
            links: currents.links,
            sources: currents.sources,
            returns: currents.returns,
            items,
        };
        Ok((flat, names))
    }

    /// Adds where one part can pass a large current, and where it brings the mains or a battery in. Nobody has to state
    /// this, so nobody can leave it out. Each side of a part counts by itself:
    /// - The side that supplies a live net is the mains input. The other nets there lead back to the mains.
    /// - The side that supplies a battery net is a battery, or a charger, which counts as one. Its returns lead back to it.
    /// - A capacitor and a resistor of 1 kilohm or more don't count.
    /// - Two pins join their nets, unless a fuse is between them.
    /// - With more pins, all live, rectified, neutral, earth and battery nets there are joined. If one is live or rectified,
    ///   so are the hot ones. Inputs and outputs don't count: they only carry a signal.
    fn currents(&self, at: usize, found: &mut Currents) {
        let part = &self.parts[at];
        let device = &self.devices[part.device];
        if device.capacitor {
            return;
        }
        if let Some((least, _)) = part.ohms {
            if least >= SMALL {
                return;
            }
        }
        // What stands on a net joins it at this part alone, so no large current has a way through there. `schematic`
        // checks that it is the only one.
        if self.is_tie(at) {
            return;
        }
        let mut side = 0;
        while side < device.sides.len() {
            let mut pins = 0;
            let mut live = false;
            let mut source = None;
            let mut k = 0;
            while k < device.pins.len() {
                if device.pins[k].side == side {
                    pins += 1;
                    if let Some(net) = part.nets[k] {
                        let mains = match self.nets[net].kind {
                            Kind::Live => true,
                            _ => false,
                        };
                        let after = match self.nets[net].kind {
                            Kind::Rectified => true,
                            _ => false,
                        };
                        live = live || mains || after;
                        if let Role::PowerOut = device.pins[k].role {
                            if mains || is_battery(self.nets[net].kind) {
                                source = Some(net);
                            }
                        }
                    }
                }
                k += 1;
            }
            let mut nets: Vec<usize> = Vec::new();
            k = 0;
            while k < device.pins.len() {
                if device.pins[k].side == side {
                    if let Some(net) = part.nets[k] {
                        let role = device.pins[k].role;
                        if source.is_some() {
                            match role {
                                Role::PowerOut => found.sources.push(net),
                                Role::Return => found.returns.push(net),
                                _ => {}
                            }
                        } else if (pins == 2 || (carries(role) && large(self.nets[net].kind, live))) && !nets.contains(&net) {
                            nets.push(net);
                        }
                    }
                }
                k += 1;
            }
            let mut i = 0;
            while i < nets.len() {
                let mut j = 0;
                while j < i {
                    if !self.fused(at, nets[i], nets[j]) {
                        found.links.push(Link { a: nets[j], b: nets[i] });
                    }
                    j += 1;
                }
                i += 1;
            }
            side += 1;
        }
        // Whatever a path joins is joined, whatever the kinds of its nets are.
        for path in &self.paths {
            if path.part == at && path.milliamps.is_none() {
                if let (Some(a), Some(b)) = (part.nets[path.a], part.nets[path.b]) {
                    found.links.push(Link { a, b });
                }
            }
        }
    }

    /// Whether a part with two pins joins a low voltage to the very net that it stands on.
    pub fn is_tie(&self, at: usize) -> bool {
        let part = &self.parts[at];
        if part.nets.len() != 2 || part.ohms.is_none() {
            return false;
        }
        if let (Some(a), Some(b)) = (part.nets[0], part.nets[1]) {
            let rides = |net: usize, on: usize| match self.nets[net].kind {
                Kind::Riding => self.nets[net].stands_on == Some(on),
                _ => false,
            };
            return rides(a, b) || rides(b, a);
        }
        false
    }

    /// Whether a fuse is all that joins these two nets inside a part.
    fn fused(&self, at: usize, a: usize, b: usize) -> bool {
        let part = &self.parts[at];
        for path in &self.paths {
            if path.part == at && path.milliamps.is_some() {
                let (x, y) = (part.nets[path.a], part.nets[path.b]);
                if (x == Some(a) && y == Some(b)) || (x == Some(b) && y == Some(a)) {
                    return true;
                }
            }
        }
        false
    }
}

/// Where a large current can flow through the parts, and where it comes in and goes back.
struct Currents {
    links: Vec<Link>,
    sources: Vec<usize>,
    returns: Vec<usize>,
}

/// Whether a pin can carry more than a signal.
fn carries(role: Role) -> bool {
    match role {
        Role::Input | Role::Asked | Role::Pulled | Role::Output | Role::Both | Role::TriState | Role::Unused => false,
        Role::Pulls | Role::PowerIn | Role::PowerOut | Role::Return | Role::Passive => true,
    }
}

/// Whether a net of this kind can carry a large current into a part that has a live or rectified net, or one that hasn't.
fn large(kind: Kind, live: bool) -> bool {
    match kind {
        Kind::Live | Kind::Rectified | Kind::Neutral | Kind::Earth | Kind::Battery => true,
        Kind::Hot => live,
        Kind::Divided | Kind::Low | Kind::Contact | Kind::Riding | Kind::Swing => false,
    }
}

/// How close to live a kind of net is.
fn danger(kind: Kind) -> u8 {
    match kind {
        Kind::Live | Kind::Contact => 8,
        Kind::Rectified => 7,
        Kind::Riding => 6,
        Kind::Divided => 5,
        Kind::Hot => 4,
        Kind::Neutral => 3,
        Kind::Earth => 2,
        Kind::Swing => 1,
        Kind::Low | Kind::Battery => 0,
    }
}

pub fn is_battery(kind: Kind) -> bool {
    match kind {
        Kind::Battery => true,
        _ => false,
    }
}

fn one(form: Result<Form, String>) -> Result<Vec<Form>, String> {
    let mut forms = Vec::new();
    forms.push(form?);
    Ok(forms)
}

fn item_name(names: &Names, i: usize) -> &str {
    if i < names.items.len() { names.items[i].as_str() } else { "an unknown item" }
}

fn net_name(names: &Names, n: usize) -> &str {
    if n < names.nets.len() { names.nets[n].as_str() } else { "a net" }
}

/// Says in words why the proved crate refused a board.
pub fn explain(fault: Fault, names: &Names) -> String {
    let stored = |n: usize| names.batteries.contains(&n);
    match fault {
        Fault::TooClose(i, j) => {
            format!("spacing: {} and {} are too close", item_name(names, i), item_name(names, j))
        }
        Fault::NearEdge(i) => format!("edge: {} is too close to the board's edge", item_name(names, i)),
        Fault::NoNet(i) => format!("{} names a net that isn't there", item_name(names, i)),
        Fault::WrongNet(i) => format!("netlist: {} isn't on its pin's net", item_name(names, i)),
        Fault::NoPad(k) => {
            let name = if k < names.pins.len() { names.pins[k].as_str() } else { "a pin" };
            format!("netlist: {} has no pad on the board yet", name)
        }
        Fault::Open(i, j) => format!(
            "netlist: {} and {} share a net, but no copper wide enough joins them",
            item_name(names, i),
            item_name(names, j)
        ),
        Fault::Loose(i) => format!("netlist: {} is joined to no pad", item_name(names, i)),
        Fault::Thin(i) => format!("current: {} is too narrow for its fuse or its stated current", item_name(names, i)),
        Fault::Via(i) => format!(
            "current: {} carries what a fuse lets through or a stated current, and this tool doesn't know how much a via can carry",
            item_name(names, i)
        ),
        Fault::Bare(i) => {
            format!("current: {} takes its current from no plate or track that is wide enough", item_name(names, i))
        }
        Fault::NoFuse(i) if i < names.on.len() && stored(names.on[i]) => {
            format!("current: {} is on a battery's net that no fuse feeds", item_name(names, i))
        }
        Fault::NoFuse(i) => format!("current: {} is on a mains net that no fuse feeds", item_name(names, i)),
        Fault::Unfused(n) if stored(n) => format!(
            "current: a battery gets to {} with no fuse in between, or a battery or a charger comes in at two places",
            net_name(names, n)
        ),
        Fault::Unfused(n) => {
            format!("current: the mains gets to {} with no fuse in between, or comes in at two places", net_name(names, n))
        }
        Fault::BigFuse(n) => format!(
            "current: the fuses that feed {} add up to more than the copper table covers (20 A)",
            net_name(names, n)
        ),
        Fault::NoSource => {
            String::from("current: no part brings the mains in. Its live pin has to be a power_out, with its neutral and earth as power_return")
        }
    }
}
