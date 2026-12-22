"""Replays a trial and measures how near the arm, its tools and what they carry come to things that the trial's own contact
leaves out: the nest's posts, the lid, the base, the screw stand and the bench. The first round declared that the arm's
own links touch nothing; this checks it.

  clash.py OUT ARM[,ARM] WAY[,WAY] MM SEED     prints and writes the nearest approach of each pair
"""
import json, os, sys
import numpy as np
import mujoco
import run

FAR = 0.2


def groups(m):
    """Geoms by what they are. The carried tool is told apart by which one is on the flange."""
    kind = {}
    for g in range(m.ngeom):
        name, body = m.geom(g).name, m.body(int(m.geom_bodyid[g])).name
        b = int(m.geom_bodyid[g])
        up = []
        while b:
            up.append(m.body(b).name)
            b = int(m.body_parentid[b])
        mat = m.mat(int(m.geom_matid[g])).name if m.geom_matid[g] >= 0 else ""
        if body in ("vac", "drv", "nose"):
            kind[g] = "vacuum head" if body == "vac" else "screwdriver"
        elif body.startswith("link") or body == "stand":
            kind[g] = "arm " + body
        elif mat == "post" and "base" in up:
            kind[g] = "post"
        elif mat == "post":
            kind[g] = "screw stand"
        elif "lid" in up and name == "lid_plate":
            kind[g] = "lid"
        elif "base" in up and mat == "base":
            kind[g] = "base"
        elif mat == "bench":
            kind[g] = "bench"
    return kind


def nearest(trial, frames):
    """The nearest approach of each pair over the frames, mm; less than 0 is an overlap."""
    m = trial.m
    d = mujoco.MjData(m)
    kind = groups(m)
    movers = {g: k for g, k in kind.items() if k in ("vacuum head", "screwdriver") or k.startswith("arm link")}
    things = {g: k for g, k in kind.items() if k in ("post", "screw stand", "lid", "base", "bench")}
    best = {}
    line = np.zeros(6)
    for t, qpos, tool in frames:
        d.qpos[:] = qpos
        mujoco.mj_kinematics(m, d)
        for a, ka in movers.items():
            if ka in ("vacuum head", "screwdriver") and (ka == "vacuum head") != (tool == "vac"):
                continue
            for b, kb in things.items():
                if (ka, kb) in (("vacuum head", "lid"), ("screwdriver", "lid"), ("arm link0", "bench"), ("arm link1", "bench"), ("screwdriver", "screw stand")):
                    continue          # these are meant to touch, or stand on it
                reach = m.geom_rbound[a] + (m.geom_rbound[b] or 9)
                if m.geom_rbound[b] and np.linalg.norm(d.geom_xpos[a] - d.geom_xpos[b]) - reach > FAR:
                    continue
                far = mujoco.mj_geomDistance(m, d, a, b, FAR, line)
                if far < best.get((ka, kb), (9,))[0]:
                    best[(ka, kb)] = (far, round(float(t), 2), m.geom(a).name)
    return [{"a": a, "b": b, "nearest_mm": round(v[0] / run.MM, 2), "at_s": v[1], "geom": v[2]} for (a, b), v in sorted(best.items(), key=lambda kv: kv[1][0])]


if __name__ == "__main__":
    out, arms, ways, mm, seed = sys.argv[1], sys.argv[2].split(","), sys.argv[3].split(","), float(sys.argv[4]), int(sys.argv[5])
    rows = []
    for arm in arms:
        place = json.load(open(os.path.join(run.ROOT, "results/cell", f"reach-{arm}.json")))
        for way in ways:
            rng = np.random.default_rng([seed, 11])
            a = rng.uniform(0, 2 * np.pi)
            t = run.Trial(arm, place, way, (mm * run.MM * np.cos(a), mm * run.MM * np.sin(a)), 0.0, seed, film=0.1)
            t.run("full")
            near = nearest(t, t.frames)
            rows.append({"arm": arm, "way": way, "mm": mm, "seed": seed, "frames": len(t.frames), "pairs": near})
            print(arm, way, mm, [f"{r['a']} to {r['b']}: {r['nearest_mm']}" for r in near[:6]], flush=True)
    run.write(os.path.join(out, f"clash-{'+'.join(arms)}-{'+'.join(ways)}-{mm:g}-{seed}.json"), {"about": "Raw nearest approaches from cell/clash.py. Nothing here is judged.", "rows": rows})
