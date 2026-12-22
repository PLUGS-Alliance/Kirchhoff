"""Can the built board go into the base, and does it have to tilt? A search of the shapes alone: no robot, no force, no time.

  python3 cell/board.py OUT

The board and every part on it move as one solid. The base stands still, with or without the panel connectors in its long
wall. The search looks at every place on a grid of three: across the box, up, and the tilt about the long side. It walks
from above the rim to 0.5 mm over the seat, and keeps `GAP` clear of everything. Of the ways in it takes the one with the
least tilt. Cables, hands and grippers are not in it, so "yes" means that the shapes allow it, and no more.
Why Python: the same reason as run.py, MuJoCo's collision check.
"""
import json, os, sys, time
from collections import deque
import numpy as np
import mujoco
import run

MM = 1e-3
GAP = 0.3                       # mm kept clear
KIT = json.load(open(os.path.join(run.ROOT, "worlds/kit.json")))["figures"]
BODY, NUT = KIT["fitting_body"]["values"], KIT["fitting_nut"]["values"]


def model(connectors):
    s, B = run.SOLIDS, []
    pocket = next(p for p in s["base"]["prisms"] if p["what"] == "the pocket")
    (x0, x1), (y0, y1) = pocket["x"], pocket["y"]
    still = lambda name, x, y, z: B.append(run.box(name, [a * MM for a in x], [a * MM for a in y], [a * MM for a in z], 'contype="0" conaffinity="1" material="base"'))
    still("floor", [x0, x1], [y0, y1], [0, 3])
    still("wall_low", [x0, x1], [y0 - 14, y0], [0, 49])
    still("wall_high", [x0, x1], [y1, y1 + 14], [0, 49])
    still("wall_left", [x0 - 14, x0], [y0 - 14, y1 + 14], [0, 49])
    still("wall_right", [x1, x1 + 14], [y0 - 14, y1 + 14], [0, 49])
    for k, p in enumerate(s["base"]["prisms"]):
        if p["what"] in ("a block", "a boss"):
            if p["y"][0] == p["y"][1]:        # a round one is given by its width and its middle
                x, r = sum(p["x"]) / 2, (p["x"][1] - p["x"][0]) / 2
                B.append(f'<geom name="boss{k}" type="cylinder" fromto="{x * MM} {p["y"][0] * MM} {p["z"][0] * MM} {x * MM} {p["y"][0] * MM} {p["z"][1] * MM}" size="{r * MM}" contype="0" conaffinity="1" material="base"/>')
            else:
                still(f"{p['what'][2:]}{k}", p["x"], p["y"], p["z"])
    if connectors:
        for e in s["base"].get("bores", []):
            if e["what"].startswith("PV"):
                x, _, z = e["at"]
                for name, r, reach in (("body", BODY[0], BODY[1]), ("nut", NUT[0], NUT[1])):
                    B.append(f'<geom name="{e["what"]} {name}" type="cylinder" fromto="{x * MM} {(y1 - reach) * MM} {z * MM} {x * MM} {y1 * MM} {z * MM}" size="{r * MM}" contype="0" conaffinity="1" rgba="0.80 0.20 0.10 1"/>')
    at, size = np.array(s["board"]["at"]), np.array(s["board"]["size"])
    mid = at + size / 2
    M = [run.box("board", *[[(at[k] - mid[k]) * MM, (at[k] + size[k] - mid[k]) * MM] for k in range(3)], 'contype="1" conaffinity="0" material="board"')]
    for p in s["parts"]:
        M.append(run.box("part " + p["part"], *[[(a - mid[k]) * MM for a in p["xyz"[k]]] for k in range(3)], 'contype="1" conaffinity="0" material="part"'))
    xml = (f'<mujoco><visual><global offwidth="1600" offheight="1000"/><headlight ambient="0.45 0.45 0.45" diffuse="0.5 0.5 0.5"/></visual><asset><material name="base" rgba="0.24 0.27 0.31 1"/><material name="board" rgba="0.10 0.42 0.28 1"/><material name="part" rgba="0.72 0.72 0.70 1"/></asset><default><geom margin="{GAP * MM}"/></default><worldbody>{"".join(B)}<body name="board" pos="{run.nums(mid * MM)}"><freejoint/><inertial pos="0 0 0" mass="1" diaginertia="0.01 0.01 0.01"/>{"".join(M)}</body></worldbody></mujoco>')
    return mujoco.MjModel.from_xml_string(xml), mid


def search(connectors, step=1.0, turn=1.5):
    """Dijkstra's walk by the largest tilt on the way: from any place above the rim to the seat."""
    m, mid = model(connectors)
    d = mujoco.MjData(m)
    seen, hits = {}, {}

    def free(y, z, a):
        d.qpos[:3] = [mid[0] * MM, (mid[1] + y) * MM, (mid[2] + z) * MM]
        d.qpos[3:7] = [np.cos(a / 2), np.sin(a / 2), 0, 0]
        mujoco.mj_kinematics(m, d)
        mujoco.mj_collision(m, d)
        near = [c for c, far in zip(d.contact.geom, d.contact.dist) if far < GAP * MM]
        for c in near:
            pair = " and ".join(sorted(m.geom(int(g)).name for g in c))
            hits[pair] = hits.get(pair, 0) + 1
        return not near

    def ok(k):
        if k not in seen:
            y, z, a = k
            seen[k] = abs(y) <= 24 / step and 0 <= z <= 75 / step and abs(a) <= 48 / turn and free(y * step, 0.5 + z * step, np.radians(a * turn))
        return seen[k]

    # The check has to see a clash that is there: the board pushed through the floor, and through the long wall.
    if free(0, -5, 0) or free(12, 20, 0):
        raise RuntimeError("the collision check is blind")
    # From the seat outwards, the smallest allowed tilt first: the first limit that lets the board out is the least tilt.
    hits.clear()
    start = (0, 0, 0)
    if not ok(start):
        return {"in": False, "why": "it does not fit when seated: " + ", ".join(hits)}
    for most in range(0, int(48 / turn) + 1):
        back, line, high = {start: None}, deque([start]), start
        while line:
            k = line.popleft()
            if k[1] > high[1]:
                high = k
            if k[1] * step >= 70:
                path = []
                while k is not None:
                    path.append([round(k[0] * step, 2), round(0.5 + k[1] * step, 2), round(k[2] * turn, 2)])
                    k = back[k]
                return {"in": True, "least_tilt_deg": most * turn, "path_y_z_tilt": path, "places_looked_at": len(seen)}
            for dy, dz, da in ((0, 1, 0), (1, 0, 0), (-1, 0, 0), (0, 0, 1), (0, 0, -1), (0, -1, 0)):
                n = (k[0] + dy, k[1] + dz, k[2] + da)
                if n not in back and abs(n[2]) <= most and ok(n):
                    back[n] = k
                    line.append(n)
        if most == 0:
            straight = high[1] * step + 0.5
            worst = max(hits, key=hits.get) if hits else ""
    return {"in": False, "highest_with_no_tilt_mm": straight, "against": worst, "places_looked_at": len(seen)}


if __name__ == "__main__":
    out = {"about": "Shapes only, from cell/board.py: no robot and no force. y and z in mm from the seat, tilt in degrees about the long side.", "gap_mm": GAP}
    for name, fitted in (("bare wall", False), ("connectors fitted", True)):
        t = time.time()
        out[name] = search(fitted)
        print(name, {k: v for k, v in out[name].items() if k != "path_y_z_tilt"}, round(time.time() - t, 1), "s", flush=True)
    run.write(os.path.join(sys.argv[1], "board-in.json"), out)
