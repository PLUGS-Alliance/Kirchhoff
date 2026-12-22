"""Replays a trial and measures how near the arm, its tools and what they carry come to things that the trial's own contact
leaves out: the nest's posts, the lid, the base, the screw stand and the bench. The first round declared that the arm's
own links touch nothing; this checks it.

  clash.py OUT ARM[,ARM] WAY[,WAY] MM SEED     prints and writes the nearest approach of each pair
  CELL_REV=B clash.py film KEEP.npz OUT.json   the same for a whole build and teardown that cell/film.py kept, with the
                                               tools that go down inside the box, step by step
"""
import json, os, sys
import numpy as np
import mujoco
if len(sys.argv) > 1 and sys.argv[1] == "film":
    import build                  # first, because it tells run.py which revision's solids to read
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


# what each tool may touch in its work
MEANT = {("lid cups", "lid"), ("bit", "lid"), ("bit", "screw stand"), ("board cups", "transformer"), ("board cups", "part L4"), ("arm link0", "bench"), ("arm link1", "bench")}
CHANGE = 1.0                      # s after a change of tool. The change is declared, in the air: a longer tool may appear inside the work until the arm is up
NEAR = 0.01                       # m: what comes no nearer than this is left out
IN_USE = {"vac": ("lid cups",), "drv": ("can", "bit"), "grip": ("can", "finger"), "cup2": ("board cups", "bar of the board cups")}


def whole(keep, to):
    k = np.load(keep)
    row = json.loads(str(k["row"]))
    m = build.model(row["arm"], tuple(k["foot"]), tuple(k["shift"]), float(k["turn"]), None, float(k["yaw"]))
    d = mujoco.MjData(m)
    movers, things = {}, {}
    for g in range(m.ngeom):
        name, mat = m.geom(g).name, m.mat(int(m.geom_matid[g])).name if m.geom_matid[g] >= 0 else ""
        up, b = [], int(m.geom_bodyid[g])
        while b:
            up.append(m.body(b).name)
            b = int(m.body_parentid[b])
        own = up[0] if up else ""
        if own == "vac":
            movers[g] = "lid cups"
        elif own == "cup2":
            movers[g] = "board cups" if mat == "rubber" else "bar of the board cups"
        elif name == "drv_can":
            movers[g] = "can"
        elif own == "nose" and name != "probe":
            movers[g] = "bit" if name == "bit" else "finger"
        elif own.startswith("link"):
            movers[g] = "arm " + own
        elif mat == "post":
            things[g] = "post" if "base" in up else "screw stand"
        elif name == "lid_plate":
            things[g] = "lid"
        elif mat == "base":
            things[g] = "box"
        elif mat == "header":
            things[g] = "header"
        elif name.startswith("part_"):
            things[g] = "transformer" if name.startswith("part_T") else "part " + name[5:]
        elif mat == "bench":
            things[g] = "bench"
    best, line = {}, np.zeros(6)
    steps = [s for s in row["build"] + row["teardown"] if s["did"] != "not attempted"]
    ends = np.array([s["from_s"] for s in steps])
    board = {g: "the board, carried" for g in range(m.ngeom) if m.geom(g).name == "board_plate" or m.geom(g).name.startswith("part_")}
    A, B = np.array(list(movers) + list(board)), np.array(list(things))
    name_a, name_b = {**movers, **board}, things
    use = {tool: np.array([g in board and tool == "cup2" or g in movers and (movers[g].startswith("arm") or movers[g] in IN_USE[tool]) for g in A]) for tool in IN_USE}
    may = np.array([[(name_a[a], name_b[b]) not in MEANT and (a not in board or name_b[b] == "post") for b in B] for a in A])
    flat = m.geom_rbound[B] == 0                          # the bench is a plane, with no radius
    last, since = None, -9.0
    for t, qpos, tool in zip(k["when"], k["q"], k["tool"]):
        step = steps[max(0, int(np.searchsorted(ends, t, "right")) - 1)]["step"]
        if str(tool) != last:
            last, since = str(tool), t
        if t - since < CHANGE:
            step = "change of tool"
        d.qpos[:] = qpos
        mujoco.mj_kinematics(m, d)
        gap = np.linalg.norm(d.geom_xpos[A][:, None] - d.geom_xpos[B][None], axis=2) - m.geom_rbound[A][:, None] - m.geom_rbound[B][None]
        for i, j in zip(*np.nonzero(may & use[str(tool)][:, None] & ((gap < NEAR) | flat))):
            a, b = int(A[i]), int(B[j])
            if step == "find the base" and name_a[a] == "bit" and name_b[b] == "box":
                continue                                  # it feels for the rim there
            far = mujoco.mj_geomDistance(m, d, a, b, NEAR, line)
            kb = name_b[b]
            key = (step, name_a[a], kb.split(" ")[0] if kb.startswith("part") else kb)
            if far < best.get(key, (NEAR,))[0]:
                best[key] = (far, round(float(t), 2), kb)
    rows = [{"step": k0, "a": a, "b": v[2], "nearest_mm": round(v[0] / run.MM, 2), "at_s": v[1]} for (k0, a, _), v in sorted(best.items(), key=lambda kv: kv[1][0])]
    run.write(to, {"about": "Raw nearest approaches of the arm and its tools, from cell/clash.py. Less than 0 is an overlap. Nothing here is judged.", "rev": row["rev"], "arm": row["arm"], "mm": row["mm"], "seed": row.get("seed"), "sense": row["sense"], "frames": len(k["when"]), "pairs": rows})
    for r in rows[:14]:
        print(r)


if __name__ == "__main__" and sys.argv[1] == "film":
    whole(sys.argv[2], sys.argv[3])
elif __name__ == "__main__":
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
