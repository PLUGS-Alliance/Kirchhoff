//! A drawn board, replayed from its log of edits, and what can be counted on it.
//!
//! The drawing server's own code replays the log, so a pad lies here where the server's checks see it. Lengths come in
//! whole nanometres and go out in millimetres.

use drawing::api;
use drawing::design::{placed, Design, On, Shape};
use json::Json;

use crate::Reading;

const MM: f64 = 1.0e6;

/// Replays a log: one `{"tool", "args"}` on each line. Lines whose tool changes nothing are passed over.
pub fn replay(text: &str) -> Result<Design, String> {
    let mut design: Option<Design> = None;
    let mut number = 0;
    for line in text.lines() {
        number += 1;
        if line.trim().is_empty() {
            continue;
        }
        let entry = json::parse(line).map_err(|why| format!("line {}: {}", number, why))?;
        let tool = match entry.get("tool") {
            Some(Json::Text(tool)) => tool.clone(),
            _ => return Err(format!("line {} has no tool", number)),
        };
        if !api::is_edit(&tool) {
            continue;
        }
        let Some(args) = entry.get("args") else {
            return Err(format!("line {} has no args", number));
        };
        api::apply(&mut design, &tool, args).map_err(|why| format!("line {}, {}: {}", number, tool, why))?;
    }
    design.ok_or(String::from("the log starts no board"))
}

fn far(a: (i64, i64), b: (i64, i64)) -> f64 {
    let (x, y) = ((a.0 - b.0) as f64, (a.1 - b.1) as f64);
    (x * x + y * y).sqrt()
}

/// The length of the shortest tree of straight lines from pad to pad that joins these points (Prim's way).
pub fn tree(points: &Vec<(i64, i64)>) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let mut best = Vec::new();
    let mut held = Vec::new();
    for point in points {
        best.push(far(points[0], *point));
        held.push(false);
    }
    held[0] = true;
    let mut sum = 0.0;
    let mut step = 1;
    while step < points.len() {
        let mut next: Option<usize> = None;
        let mut i = 0;
        while i < points.len() {
            if !held[i] && next.map_or(true, |n: usize| best[i] < best[n]) {
                next = Some(i);
            }
            i += 1;
        }
        let Some(at) = next else {
            break;
        };
        held[at] = true;
        sum += best[at];
        let mut i = 0;
        while i < points.len() {
            let way = far(points[at], points[i]);
            if !held[i] && way < best[i] {
                best[i] = way;
            }
            i += 1;
        }
        step += 1;
    }
    sum
}

/// The end of a track: its net, its side, its place, and the way it leaves.
struct End {
    net: usize,
    back: bool,
    at: (i64, i64),
    way: (i64, i64),
}

/// Two ways from one point go straight on if they are opposite.
fn straight(a: (i64, i64), b: (i64, i64)) -> bool {
    let cross = a.0 as f64 * b.1 as f64 - a.1 as f64 * b.0 as f64;
    let along = a.0 as f64 * b.0 as f64 + a.1 as f64 * b.1 as f64;
    cross.abs() <= 1.0e-6 * along.abs() && along < 0.0
}

/// How many places two track ends meet, and no third, at an angle.
fn bends(ends: &mut Vec<End>) -> usize {
    ends.sort_by(|a, b| (a.net, a.back, a.at.0, a.at.1).cmp(&(b.net, b.back, b.at.0, b.at.1)));
    let mut bends = 0;
    let mut i = 0;
    while i < ends.len() {
        let mut j = i + 1;
        while j < ends.len() && ends[j].net == ends[i].net && ends[j].back == ends[i].back && ends[j].at == ends[i].at {
            j += 1;
        }
        if j - i == 2 && !straight(ends[i].way, ends[i + 1].way) {
            bends += 1;
        }
        i = j;
    }
    bends
}

/// Every measure of a board.
pub fn measure(design: &Design) -> Vec<Reading> {
    let mut pads: Vec<Vec<(i64, i64)>> = Vec::new();
    let mut run = Vec::new();
    let mut plated = Vec::new();
    for _ in &design.nets {
        pads.push(Vec::new());
        run.push(0.0f64);
        plated.push(false);
    }
    let (mut joined, mut every, mut holes, mut lone) = (0usize, 0usize, 0usize, 0usize);
    let mut drills: Vec<i64> = Vec::new();
    let mut covered = 0.0;
    let mut standing = 0usize;
    for part in &design.parts {
        let (Some(footprint), Some(place)) = (part.footprint, &part.place) else {
            lone += 1;
            continue;
        };
        standing += 1;
        let footprint = &design.footprints[footprint];
        let device = &design.devices[part.device];
        let mut around: Option<(i64, i64, i64, i64)> = footprint.body;
        for pad in &footprint.pads {
            every += 1;
            let lies = placed(pad, place);
            let mut pin = 0;
            while pin < device.pins.len() {
                if device.pins[pin].number == pad.pin {
                    if let Some(net) = part.nets[pin] {
                        pads[net].push((lies.x, lies.y));
                        joined += 1;
                    }
                }
                pin += 1;
            }
            if pad.drill > 0 {
                holes += 1;
                if !drills.contains(&pad.drill) {
                    drills.push(pad.drill);
                }
            }
            if footprint.body.is_none() {
                let (x0, y0, x1, y1) = (pad.x - pad.w / 2, pad.y - pad.h / 2, pad.x + pad.w / 2, pad.y + pad.h / 2);
                around = match around {
                    None => Some((x0, y0, x1, y1)),
                    Some((a, b, c, d)) => Some((a.min(x0), b.min(y0), c.max(x1), d.max(y1))),
                };
            }
        }
        if let Some((x0, y0, x1, y1)) = around {
            covered += ((x1 - x0) as f64 / MM).abs() * ((y1 - y0) as f64 / MM).abs();
        }
    }
    let (mut tracks, mut vias, mut behind) = (0usize, 0usize, 0usize);
    let mut length = 0.0;
    let mut least: Option<i64> = None;
    let mut ends = Vec::new();
    for copper in &design.copper {
        let net = match &copper.on {
            On::Net(net) => Some(*net),
            On::Pin(_, _) => None,
        };
        match &copper.shape {
            Shape::Plate { back, .. } => {
                if *back {
                    behind += 1;
                }
                if let Some(net) = net {
                    plated[net] = true;
                }
            }
            Shape::Track { x0, y0, x1, y1, width, back } => {
                tracks += 1;
                if *back {
                    behind += 1;
                }
                let long = far((*x0, *y0), (*x1, *y1));
                length += long;
                if least.map_or(true, |w: i64| *width < w) {
                    least = Some(*width);
                }
                if let Some(net) = net {
                    run[net] += long;
                    ends.push(End { net, back: *back, at: (*x0, *y0), way: (*x1 - *x0, *y1 - *y0) });
                    ends.push(End { net, back: *back, at: (*x1, *y1), way: (*x0 - *x1, *y0 - *y1) });
                }
            }
            Shape::Via { drill, .. } => {
                vias += 1;
                holes += 1;
                if !drills.contains(drill) {
                    drills.push(*drill);
                }
            }
        }
    }
    let (mut ran, mut least_run, mut compared, mut left) = (0.0, 0.0, 0usize, 0usize);
    let mut net = 0;
    while net < design.nets.len() {
        if run[net] > 0.0 && !plated[net] && pads[net].len() > 1 {
            ran += run[net];
            least_run += tree(&pads[net]);
            compared += 1;
        } else if pads[net].len() > 1 {
            left += 1;
        }
        net += 1;
    }
    let area = design.width as f64 / MM * (design.height as f64 / MM);
    let mut all = Vec::new();
    all.push(Reading::counted("tracks", tracks as f64));
    all.push(Reading::counted("track_mm", length / MM));
    if compared > 0 && least_run > 0.0 {
        let mut reading = Reading::counted("track_over_tree", ran / least_run);
        reading.how = format!("over the {} nets that tracks alone join; {} nets with a plate or no track are left out", compared, left);
        all.push(reading);
    } else {
        all.push(Reading::unknown("track_over_tree", "no net is joined by tracks alone"));
    }
    all.push(Reading::counted("bends", bends(&mut ends) as f64));
    all.push(Reading::counted("vias", vias as f64));
    all.push(Reading::counted("holes", holes as f64));
    all.push(Reading::counted("drills", drills.len() as f64));
    all.push(Reading::counted("copper_sides", if behind > 0 { 2.0 } else { 1.0 }));
    let mut share = Reading::counted("part_share", covered / area);
    share.how = format!("counted over the {} parts that stand on the board; {} don't yet", standing, lone);
    all.push(share);
    all.push(Reading::counted("pads_per_cm2", every as f64 / (area / 100.0)));
    all.push(Reading::counted("joined_pads", joined as f64));
    match least {
        Some(width) => all.push(Reading::counted("narrowest_mm", width as f64 / MM)),
        None => all.push(Reading::unknown("narrowest_mm", "there is no track")),
    }
    all
}
