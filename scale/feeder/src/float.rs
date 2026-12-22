//! A control: a simpler home and the same feeder in 64-bit floating point.
//!
//! The same physics done in another order rounds another way. This is here to show what the whole numbers buy, and it
//! must be seen to fail the test that they pass.

use crate::case::*;

pub const F: usize = 5; // air, mass, heat pump on, seconds left, joules

fn unit(x: i64) -> f64 {
    x as f64 / 4294967296.0
}

/// One feeder's homes and wires in `f64`, by a walk down the wires or by the matrix. Gives a hash
/// of every voltage's bits at every second.
pub fn whole(case: &Case, feeder: usize, steps: i64, matrix: bool) -> u64 {
    let c = &case.shared;
    let n = case.transformers();
    let (ao, am, aq) = (unit(c[AIR_OUT]), unit(c[AIR_MASS]), unit(c[AIR_QA]) / 16777216.0);
    let (mo, ma) = (unit(c[MASS_OUT]), unit(c[MASS_AIR]));
    let down = 1.0 / (16777216.0 * 1048576.0);
    let k = |i: usize| c[i] as f64 * down;
    let (rb, xb, rl, xl, rt, xt) = (k(R_BACK), k(X_BACK), k(R_LATERAL), k(X_LATERAL), k(R_LAST), k(X_LAST));
    let z = c[Z_SHARE] as f64 / 1024.0;
    let own = feeder * case.count();
    let mut s = vec![0.0; case.count() * F];
    for h in 0..case.count() {
        s[h * F] = case.start[(own + h) * S + AIR] as f64 / 16777216.0;
        s[h * F + 1] = case.start[(own + h) * S + MASS] as f64 / 16777216.0;
    }
    let mut v = vec![1.0; n];
    let (mut p, mut q) = (vec![0.0; n], vec![0.0; n]);
    let mut marks = vec![FOLD_START; n];
    for t in 0..steps {
        let minute = (t / 60) as usize % MINUTES * M;
        let out = case.minutes[minute + TO] as f64 / 16777216.0;
        for k in 0..n {
            p[k] = 0.0;
            q[k] = 0.0;
            for h in k * case.homes..(k + 1) * case.homes {
                let o = (own + h) * P;
                let at = h * F;
                let set = case.own[o + SET] as f64 / 16777216.0;
                let size = case.own[o + HP_SIZE] as f64 / 1024.0;
                if s[at + 3] > 0.0 {
                    s[at + 3] -= 1.0;
                } else if s[at + 2] == 0.0 && s[at] < set - 0.5 {
                    s[at + 2] = 1.0;
                    s[at + 3] = c[HP_WAIT] as f64;
                } else if s[at + 2] == 1.0 && s[at] > set + 0.5 {
                    s[at + 2] = 0.0;
                    s[at + 3] = c[HP_WAIT] as f64;
                }
                let mean = case.minutes[minute + LOAD] as f64 * case.own[o + LOAD_SCALE] as f64 / 1024.0;
                let base = mean * ((1.0 - z) + z * v[k] * v[k]);
                let pump = s[at + 2] * case.minutes[minute + HP_DRAW] as f64 * size;
                let heat = s[at + 2] * case.minutes[minute + HP_HEAT] as f64 * size + base;
                let sun = case.own[o + PV_W] as f64 * case.minutes[minute + SUN] as f64 / 1024.0;
                let (air, mass) = (s[at], s[at + 1]);
                s[at] = air + ao * (out - air) + am * (mass - air) + aq * heat;
                s[at + 1] = mass + mo * (out - mass) + ma * (air - mass);
                let net = base + pump - sun;
                s[at + 4] += net;
                p[k] += net;
                q[k] += pump * 0.2;
            }
        }
        if matrix {
            for k in 0..n {
                let mut drop = 0.0;
                for j in 0..n {
                    let (kl, kd, jl, jd) = (k / case.depth, k % case.depth, j / case.depth, j % case.depth);
                    let back = (if kl < jl { kl } else { jl }) as f64 + 1.0;
                    let along = if kl == jl { (if kd < jd { kd } else { jd }) as f64 + 1.0 } else { 0.0 };
                    let last = if k == j { 1.0 } else { 0.0 };
                    drop += (rb * back + rl * along + rt * last) * p[j] + (xb * back + xl * along + xt * last) * q[j];
                }
                v[k] = 1.0 - drop;
            }
        } else {
            let (mut fp, mut fq) = (vec![0.0; case.laterals], vec![0.0; case.laterals]);
            for k in 0..n {
                fp[k / case.depth] += p[k];
                fq[k / case.depth] += q[k];
            }
            let mut l = case.laterals - 1;
            while l > 0 {
                fp[l - 1] += fp[l];
                fq[l - 1] += fq[l];
                l -= 1;
            }
            let mut head = 1.0;
            for l in 0..case.laterals {
                head -= rb * fp[l] + xb * fq[l];
                let (mut tp, mut tq) = (0.0, 0.0);
                let mut drops = vec![0.0; case.depth];
                let mut d = case.depth;
                while d > 0 {
                    d -= 1;
                    tp += p[l * case.depth + d];
                    tq += q[l * case.depth + d];
                    drops[d] = rl * tp + xl * tq;
                }
                let mut at = head;
                for d in 0..case.depth {
                    at -= drops[d];
                    v[l * case.depth + d] = at - rt * p[l * case.depth + d] - xt * q[l * case.depth + d];
                }
            }
        }
        for k in 0..n {
            marks[k] = fold(marks[k], v[k].to_bits() as i64);
        }
    }
    let mut hash = FOLD_START;
    for mark in marks.iter() {
        hash = fold(hash, *mark as i64);
    }
    hash
}
