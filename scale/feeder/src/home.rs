//! One home for one second.

use crate::case::*;

const HALF: i64 = 1 << 31;

/// A product with a share of 2^-32, to the nearest whole number.
pub fn share(x: i64) -> i64 {
    (x + HALF) >> 32
}

fn least(a: i64, b: i64) -> i64 {
    if a < b { a } else { b }
}

/// Moves a home on by one second under the voltage `v`, and gives the watts and vars that it draws from the feeder.
/// `m` is the minute's row of the table, `p` the home's figures, `s` its state.
#[inline]
pub fn step(c: &[i64], m: &[i64], p: &[i64], s: &mut [i64], t: i64, v: i64) -> (i64, i64) {
    if t % 60 == 0 {
        let r = mix((p[KEY] as u64).wrapping_add(((t / 60) as u64).wrapping_mul(0x9e37_79b9))) as i64 & 0x3fff_ffff;
        let mean = (m[LOAD] * p[LOAD_SCALE]) >> 10;
        s[DRAWN] = (mean * (512 + (r & 1023))) >> 10;
        if ((r >> 10) & 1023) < c[KETTLE_CHANCE] {
            s[DRAWN] += c[KETTLE_W];
        }
        s[TAP] = if ((r >> 20) & 1023) < m[HOT] { 1 } else { 0 };
    }
    let square = (v * v) >> 20;
    let base = (s[DRAWN] * (((1024 - c[Z_SHARE]) << 20) + c[Z_SHARE] * square)) >> 30;

    // The heat pump under its thermostat.
    if s[HP_LEFT] > 0 {
        s[HP_LEFT] -= 1;
    } else if s[HP_ON] == 0 && s[AIR] < p[SET] - c[BAND] {
        s[HP_ON] = 1;
        s[HP_LEFT] = c[HP_WAIT];
    } else if s[HP_ON] == 1 && s[AIR] > p[SET] + c[BAND] {
        s[HP_ON] = 0;
        s[HP_LEFT] = c[HP_WAIT];
    }
    let heat = (s[HP_ON] * m[HP_HEAT] * p[HP_SIZE]) >> 10;
    let pump = (s[HP_ON] * m[HP_DRAW] * p[HP_SIZE]) >> 10;

    // The water heater: in the peak it waits until the tank is at its floor.
    let low = if m[PEAK] == 1 { c[TANK_FLOOR] } else { c[TANK_LOW] };
    if s[TANK] < low {
        s[WH_ON] = 1;
    } else if s[TANK] > c[TANK_HIGH] {
        s[WH_ON] = 0;
    }
    // The panel sheds it while the home is over its limit.
    let crowded = base + pump + c[WH_DRAW] > c[PANEL_W];
    let wh = if crowded { 0 } else { s[WH_ON] };

    // The inverter: off after a trip; otherwise less power as the voltage rises, and vars against the voltage. It moves
    // towards both over a few seconds, as a real one does. Without that, many inverters that answer one another's
    // voltage a second late can swing for ever.
    if s[AWAY] > 0 {
        s[AWAY] -= 1;
        s[OVER] = 0;
        s[WATTS] = 0;
        s[VARS] = 0;
    } else {
        let mut sun = (p[PV_W] * m[SUN]) >> 10;
        if v > c[VW_FROM] {
            let room = if v < c[VW_TO] { c[VW_TO] - v } else { 0 };
            sun = sun * room / (c[VW_TO] - c[VW_FROM]);
        }
        let most = (p[PV_W] * c[Q_MOST]) >> 10;
        let mut vars = 0;
        if v > c[VQ_DEAD_HIGH] {
            vars = most * (least(v, c[VQ_HIGH]) - c[VQ_DEAD_HIGH]) / (c[VQ_HIGH] - c[VQ_DEAD_HIGH]);
        } else if v < c[VQ_DEAD_LOW] {
            let down = if v > c[VQ_LOW] { v } else { c[VQ_LOW] };
            vars = -(most * (c[VQ_DEAD_LOW] - down) / (c[VQ_DEAD_LOW] - c[VQ_LOW]));
        }
        s[WATTS] += (((sun << 10) - s[WATTS]) * c[LAG]) >> 10;
        s[VARS] += (((vars << 10) - s[VARS]) * c[LAG]) >> 10;
        if v > c[V_TRIP] {
            s[OVER] += 1;
            if s[OVER] >= c[TRIP_HOLD] {
                s[AWAY] = c[RETURN_WAIT];
                s[OVER] = 0;
                s[TRIPS] += 1;
            }
        } else {
            s[OVER] = 0;
        }
    }
    let (sun, vars) = (s[WATTS] >> 10, s[VARS] >> 10);

    // The two batteries: each takes what is left over, and gives it back in the peak.
    let mut net = base + pump + wh * c[WH_DRAW] - sun;
    for (level, most_j, most_w) in [(SOC, p[BAT_J], p[BAT_W]), (PLUG, p[PLUG_J], p[PLUG_W])] {
        if net < 0 && !crowded {
            let charge = least(least(-net, most_w), most_j - s[level]);
            s[level] += (charge * c[CHARGE]) >> 10;
            net += charge;
        } else if net > 0 && m[PEAK] == 1 {
            let given = least(least(net, most_w), s[level]);
            s[level] -= given;
            net -= given;
        }
    }

    // The heat: the devices' and the sun's into the air and the mass, and the water heater's out of the air.
    let to_mass = (base * c[TO_MASS]) >> 10;
    let qa = heat + base - to_mass - wh * (c[WH_HEAT] - c[WH_DRAW]);
    let qm = to_mass + ((m[SUN] * c[WINDOW]) >> 10);
    let (air, mass, tank) = (s[AIR], s[MASS], s[TANK]);
    s[AIR] = air + share(c[AIR_OUT] * (m[TO] - air) + c[AIR_MASS] * (mass - air) + c[AIR_QA] * qa + c[AIR_QM] * qm);
    s[MASS] = mass + share(c[MASS_OUT] * (m[TO] - mass) + c[MASS_AIR] * (air - mass) + c[MASS_QA] * qa + c[MASS_QM] * qm);
    let tap = s[TAP] * c[TANK_DRAW] * (c[TANK_IN] - tank);
    s[TANK] = tank + share(c[TANK_LOSS] * (c[TANK_ROOM] - tank) + c[TANK_GAIN] * (wh * c[WH_HEAT]) + tap);

    s[JOULES] += net;
    (net, ((pump * c[HP_Q]) >> 10) + ((base * c[LOAD_Q]) >> 10) + vars)
}
