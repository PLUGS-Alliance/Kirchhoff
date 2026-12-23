//! Whether a part sits on the land that a board has for it: each pin on its own pad, its metal on the copper, its leads
//! through their holes, its body inside the room that the board keeps for it, and its height no more than the board counts
//! on. The part's shape comes from its maker's drawing and the land from the board, so a slip in either shows here.

use crate::family::{Contact, Made};
use crate::solid::{less, more};

pub struct LandPad {
    pub pin: String,
    pub x: f64,
    pub z: f64,
    pub w: f64,
    pub d: f64,
    /// The hole's diameter, or 0 for a pad on the face alone.
    pub drill: f64,
}

pub struct Land {
    pub pads: Vec<LandPad>,
    /// The part's body as the board's own checks count it: least x, least z, greatest x and greatest z.
    pub body: Option<(f64, f64, f64, f64)>,
}

/// How far a part's greatest figures are over the ones it is drawn with, in millimetres: its lead, its height, and its
/// body on each side.
#[derive(Clone, Copy)]
pub struct Most {
    pub lead: f64,
    pub height: f64,
    pub grow_x: f64,
    pub grow_z: f64,
}

pub struct Seat {
    /// How far the part is moved to lie on the land, from its own frame.
    pub dx: f64,
    pub dz: f64,
    /// Pads on which a pin of another name comes down, each as (pad, pin).
    pub wrong: Vec<(String, String)>,
    /// Pads that no metal comes near.
    pub empty: Vec<String>,
    /// Pins that stand on bare board.
    pub off: Vec<String>,
    /// The least share of a foot's metal that lies on its pad, and whose it is.
    pub least_on: Option<(String, f64)>,
    /// The least that a pad reaches past its foot's end, away from the body, and whose it is.
    pub least_toe: Option<(String, f64)>,
    /// The least room between a hole and its lead at the lead's greatest, on the diameter, less twice its offset.
    pub least_room: Option<(String, f64)>,
    /// How far the body at its greatest stands out past the room that the board keeps for it.
    pub over: f64,
}

fn middle(pads: &Vec<(f64, f64, f64, f64)>) -> (f64, f64) {
    let (mut x0, mut z0, mut x1, mut z1) = (f64::MAX, f64::MAX, -f64::MAX, -f64::MAX);
    for (x, z, w, d) in pads {
        x0 = less(x0, x - w / 2.0);
        z0 = less(z0, z - d / 2.0);
        x1 = more(x1, x + w / 2.0);
        z1 = more(z1, z + d / 2.0);
    }
    if x0 > x1 { (0.0, 0.0) } else { ((x0 + x1) / 2.0, (z0 + z1) / 2.0) }
}

fn nearest(list: &Vec<Contact>, x: f64, z: f64, holes: bool) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    let mut k = 0;
    while k < list.len() {
        if (list[k].round > 0.0) == holes {
            let (dx, dz) = (list[k].x - x, list[k].z - z);
            let d = (dx * dx + dz * dz).sqrt();
            best = match best {
                Some((b, e)) if e <= d => Some((b, e)),
                _ => Some((k, d)),
            };
        }
        k += 1;
    }
    best
}

/// Lays a part on its land. A placing machine puts the middle of a part's metal on the middle of its pads, and that is
/// what is done here: no turn, since a part that needs one is on the wrong land.
pub fn seat(made: &Made, land: &Land, most: &Most) -> Seat {
    let mut contacts = made.contacts.clone();
    let holes = land.pads.iter().any(|pad| pad.drill > 0.0);
    let (mut ours, mut theirs) = (Vec::new(), Vec::new());
    for pad in &land.pads {
        ours.push(if holes { (pad.x, pad.z, 0.0, 0.0) } else { (pad.x, pad.z, pad.w, pad.d) });
    }
    for c in &contacts {
        // A lead with no pad of its name says nothing about where the part lies.
        if !holes || land.pads.iter().any(|pad| pad.pin == c.pin) {
            theirs.push(if holes { (c.x, c.z, 0.0, 0.0) } else { (c.x, c.z, c.w, c.d) });
        }
    }
    let (a, b) = (middle(&ours), middle(&theirs));
    let (dx, dz) = (a.0 - b.0, a.1 - b.1);
    for c in &mut contacts {
        c.x += dx;
        c.z += dz;
    }
    let (mut wrong, mut empty, mut off) = (Vec::new(), Vec::new(), Vec::new());
    for pad in &land.pads {
        match nearest(&contacts, pad.x, pad.z, pad.drill > 0.0) {
            Some((k, d)) => {
                let c = &contacts[k];
                let near = d <= more(pad.w, pad.d) / 2.0 + more(c.w, c.d) / 2.0;
                if !near {
                    empty.push(pad.pin.clone());
                } else if c.pin != pad.pin {
                    wrong.push((pad.pin.clone(), c.pin.clone()));
                }
            }
            None => empty.push(pad.pin.clone()),
        }
    }
    let mut least_on: Option<(String, f64)> = None;
    let mut least_toe: Option<(String, f64)> = None;
    let mut least_room: Option<(String, f64)> = None;
    for c in &contacts {
        // The pad under it, whatever its name: a wrong name is its own finding.
        let mut best: Option<(usize, f64)> = None;
        let mut k = 0;
        while k < land.pads.len() {
            let pad = &land.pads[k];
            if (pad.drill > 0.0) == (c.round > 0.0) {
                let share = if c.round > 0.0 {
                    let (ex, ez) = (c.x - pad.x, c.z - pad.z);
                    -(ex * ex + ez * ez).sqrt()
                } else {
                    let w = less(c.x + c.w / 2.0, pad.x + pad.w / 2.0) - more(c.x - c.w / 2.0, pad.x - pad.w / 2.0);
                    let d = less(c.z + c.d / 2.0, pad.z + pad.d / 2.0) - more(c.z - c.d / 2.0, pad.z - pad.d / 2.0);
                    if w > 0.0 && d > 0.0 { w * d / (c.w * c.d) } else { 0.0 }
                };
                best = match best {
                    Some((j, s)) if s >= share => Some((j, s)),
                    _ => Some((k, share)),
                };
            }
            k += 1;
        }
        let Some((k, share)) = best else {
            off.push(c.pin.clone());
            continue;
        };
        let pad = &land.pads[k];
        if c.round > 0.0 {
            if -share > more(pad.w, pad.d) / 2.0 {
                off.push(c.pin.clone());
                continue;
            }
            let room = pad.drill - (c.round + most.lead) - 2.0 * -share;
            least_room = lower(least_room, &c.pin, room);
        } else {
            if share <= 0.0 {
                off.push(c.pin.clone());
                continue;
            }
            least_on = lower(least_on, &c.pin, share);
            // Past the foot's end, away from the body: along the way in which the foot lies farthest out from it.
            let (px, pz) = (c.x - dx - (made.lo.x + made.hi.x) / 2.0, c.z - dz - (made.lo.z + made.hi.z) / 2.0);
            let (ox, oz) = (px.abs() - (made.hi.x - made.lo.x) / 2.0, pz.abs() - (made.hi.z - made.lo.z) / 2.0);
            let toe = if ox >= oz && px.abs() > 0.2 {
                (pad.x - c.x) * sign(px) + (pad.w - c.w) / 2.0
            } else if oz > ox && pz.abs() > 0.2 {
                (pad.z - c.z) * sign(pz) + (pad.d - c.d) / 2.0
            } else {
                // A pad under the part's middle has no toe.
                continue;
            };
            least_toe = lower(least_toe, &c.pin, toe);
        }
    }
    let mut over: f64 = 0.0;
    if let Some((x0, z0, x1, z1)) = land.body {
        for one in [x0 - (made.lo.x + dx - most.grow_x), (made.hi.x + dx + most.grow_x) - x1, z0 - (made.lo.z + dz - most.grow_z), (made.hi.z + dz + most.grow_z) - z1] {
            over = if one > over { one } else { over };
        }
    }
    Seat { dx, dz, wrong, empty, off, least_on, least_toe, least_room, over }
}

fn sign(v: f64) -> f64 {
    if v < 0.0 { -1.0 } else { 1.0 }
}

fn lower(old: Option<(String, f64)>, pin: &str, v: f64) -> Option<(String, f64)> {
    match old {
        Some((name, was)) if was <= v => Some((name, was)),
        _ => Some((String::from(pin), v)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::p;
    use crate::solid::Work;

    /// A power part as its maker draws it: a tab of pin 2 at the back and two leads in front, pin 1 on the left.
    fn part() -> Made {
        let foot = |pin: &str, x: f64, z: f64, w: f64, d: f64| Contact { pin: String::from(pin), x, z, w, d, round: 0.0, rise: 0.5 };
        Made {
            work: Work::new(), contacts: vec![foot("1", -2.29, 4.2, 0.8, 1.5), foot("2", 0.0, -2.2, 5.2, 5.4), foot("3", 2.29, 4.2, 0.8, 1.5)],
            faces: Vec::new(), lo: p(-3.27, 0.0, -3.4), hi: p(3.27, 2.3, 2.7), bent: None, family: String::from("tab"),
        }
    }

    fn pad(pin: &str, x: f64, z: f64, w: f64, d: f64) -> LandPad {
        LandPad { pin: String::from(pin), x, z, w, d, drill: 0.0 }
    }

    fn land() -> Land {
        Land { pads: vec![pad("1", -2.29, 4.2, 1.3, 2.0), pad("2", 0.0, -2.2, 5.6, 5.9), pad("3", 2.29, 4.2, 1.3, 2.0)], body: Some((-3.4, -5.2, 3.4, 5.2)) }
    }

    /// A part with leads through the board, 10 mm apart.
    fn wired() -> Made {
        let lead = |pin: &str, x: f64| Contact { pin: String::from(pin), x, z: 0.0, w: 0.8, d: 0.8, round: 0.8, rise: 1.0 };
        Made { work: Work::new(), contacts: vec![lead("1", -5.0), lead("2", 5.0)], faces: Vec::new(), lo: p(-6.0, 0.0, -2.0), hi: p(6.0, 9.0, 2.0), bent: None, family: String::from("box") }
    }

    fn holes(apart: f64, drill: f64) -> Land {
        let one = |pin: &str, x: f64| LandPad { pin: String::from(pin), x, z: 0.0, w: 2.0, d: 2.0, drill };
        Land { pads: vec![one("1", -apart / 2.0), one("2", apart / 2.0)], body: Some((-6.2, -2.2, 6.2, 2.2)) }
    }

    const NONE: Most = Most { lead: 0.0, height: 0.0, grow_x: 0.0, grow_z: 0.0 };

    fn share(s: &Seat) -> f64 {
        match &s.least_on {
            Some((_, v)) => *v,
            None => -1.0,
        }
    }

    fn room(s: &Seat) -> f64 {
        match &s.least_room {
            Some((_, v)) => *v,
            None => -9.0,
        }
    }

    #[test]
    fn a_sound_land_holds_its_part() {
        let s = seat(&part(), &land(), &NONE);
        assert!(s.wrong.is_empty() && s.empty.is_empty() && s.off.is_empty());
        assert!(share(&s) > 0.99 && s.over <= 0.0);
        let s = seat(&wired(), &holes(10.0, 1.1), &NONE);
        assert!(s.wrong.is_empty() && s.empty.is_empty() && s.off.is_empty() && (room(&s) - 0.3).abs() < 1.0e-6);
    }

    #[test]
    fn a_land_drawn_in_a_mirror_is_caught() {
        let mut wrong = land();
        wrong.pads[0].x = 2.29;
        wrong.pads[2].x = -2.29;
        let s = seat(&part(), &wrong, &NONE);
        assert!(s.wrong.len() == 2 && s.empty.is_empty() && s.off.is_empty());
        // Only the names differ: the copper is where it was, so nothing but the names can show it.
        assert!(share(&s) > 0.99);
    }

    #[test]
    fn a_land_turned_or_short_of_a_pad_is_caught() {
        let mut turned = land();
        for one in &mut turned.pads {
            let (x, z, w, d) = (one.x, one.z, one.w, one.d);
            one.x = z;
            one.z = -x;
            one.w = d;
            one.d = w;
        }
        let s = seat(&part(), &turned, &NONE);
        assert!(s.wrong.len() + s.empty.len() + s.off.len() > 0);
        let mut short = land();
        short.pads.pop();
        let s = seat(&part(), &short, &NONE);
        assert!(s.off.len() > 0 || share(&s) < 0.65);
    }

    #[test]
    fn pads_too_small_for_the_feet_are_caught() {
        let mut small = land();
        small.pads[0].d = 0.7;
        small.pads[2].d = 0.7;
        assert!(share(&seat(&part(), &small, &NONE)) < 0.65);
    }

    #[test]
    fn holes_at_another_pitch_or_too_tight_are_caught() {
        assert!(room(&seat(&wired(), &holes(10.4, 1.1), &NONE)) < 0.0);
        assert!(seat(&wired(), &holes(14.0, 1.1), &NONE).off.len() == 2);
        // The lead fits as it is drawn, and not at the maker's greatest.
        let most = Most { lead: 0.1, height: 0.0, grow_x: 0.0, grow_z: 0.0 };
        assert!(room(&seat(&wired(), &holes(10.0, 0.85), &NONE)) > 0.0 && room(&seat(&wired(), &holes(10.0, 0.85), &most)) < 0.0);
    }

    #[test]
    fn a_body_past_its_outline_is_caught() {
        let most = Most { lead: 0.0, height: 0.0, grow_x: 0.9, grow_z: 0.0 };
        assert!((seat(&wired(), &holes(10.0, 1.1), &most).over - 0.7).abs() < 1.0e-6);
    }
}
