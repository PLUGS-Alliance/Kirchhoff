"""Pictures of trials that really ran: it runs one trial of run.py again, keeps its states, and draws some of them.

  MUJOCO_GL=egl python3 cell/show.py trial OUT ARM WAY MM SEED lid|full DIR
  MUJOCO_GL=egl python3 cell/show.py board OUT DIR

Nothing is posed: every picture of a trial is a state that the physics reached. The pictures of the board are places on
the path that board.py found by its search of the shapes, and no robot holds the board in them. Three things are drawn
and are not in the physics: the bench stands 30 mm higher, and the posts and the screw stand get legs to stand on it.
"""
import json, math, os, struct, sys, zlib
import numpy as np
import mujoco
import run

CAMERAS = {            # what it looks at (m, from the nest's corner), distance, turn and height of the eye
    "cell": ([0.05, 0.12, 0.17], 1.2, 215, -22),
    "near": ([0.15, 0.086, 0.05], 0.62, 235, -24),
    "side": ([0.135, 0.086, 0.040], 0.34, 262, -9),
    "board": ([0.135, 0.086, 0.040], 0.38, 180, -6),
}


def legs(m, d):
    """The boxes that only the pictures have: (middle, half size, turn) of a leg under each post and under the stand."""
    out = []
    for g in range(m.ngeom):
        if m.geom_matid[g] != m.material("post").id or m.geom_type[g] != mujoco.mjtGeom.mjGEOM_BOX:
            continue
        at, turn, half = d.geom_xpos[g], d.geom_xmat[g].reshape(3, 3), m.geom_size[g]
        foot = at[2] - half[2]
        if turn[2, 2] > 0.9999 and foot > 0.001:          # the straight part of a post, or the stand's plate
            out.append((np.array([at[0], at[1], foot / 2]), np.array([half[0], half[1], foot / 2]), turn))
    return out


def draw(m, d, cam, size=(1500, 1000), clear=False, red=(), nest=None):
    """`clear` draws the base and the lid's plate as glass; `red` names the solids to pick out."""
    at, far, turn, up = CAMERAS[cam]
    c = mujoco.MjvCamera()
    c.lookat[:], c.distance, c.azimuth, c.elevation = (run.NEST if nest is None else nest) + np.array(at), far, turn, up
    keep = m.geom_rgba.copy(), m.geom_matid.copy()
    glass = [m.material(k).id for k in ("base",)] if clear else []
    for g in range(m.ngeom):
        name = m.geom(g).name
        if clear and (name == "lid_plate" or m.geom_matid[g] in glass):
            m.geom_matid[g], m.geom_rgba[g] = -1, [0.36, 0.40, 0.45, 0.16]
        if name in red:
            m.geom_matid[g], m.geom_rgba[g] = -1, [0.80, 0.20, 0.10, 1]
    bench = [g for g in range(m.ngeom) if m.geom_matid[g] >= 0 and m.geom_matid[g] == mujoco.mj_name2id(m, mujoco.mjtObj.mjOBJ_MATERIAL, "bench")]
    stood = m.geom_pos.copy()
    for g in bench:
        m.geom_pos[g][2] = -m.geom_size[g][2] - 0.0002
    mujoco.mj_forward(m, d)
    o = mujoco.MjvOption()
    r = mujoco.Renderer(m, size[1], size[0])
    r.update_scene(d, c, o)
    for at, half, turn in (legs(m, d) if bench else ()):
        mujoco.mjv_initGeom(r.scene.geoms[r.scene.ngeom], mujoco.mjtGeom.mjGEOM_BOX, half, at, turn.flatten(), np.array([0.80, 0.80, 0.78, 1], np.float32))
        r.scene.ngeom += 1
    r.scene.flags[mujoco.mjtRndFlag.mjRND_SKYBOX] = 0
    px = r.render().copy()
    r.close()
    m.geom_rgba[:], m.geom_matid[:] = keep
    m.geom_pos[:] = stood
    px[(px == 0).all(axis=2)] = 255          # the empty sky is white paper
    return px


def png(path, px):
    """An 8-bit RGB PNG, with no image library: each row unfiltered, then packed."""
    h, w, _ = px.shape
    rows = np.hstack([np.zeros((h, 1), np.uint8), px.reshape(h, w * 3)]).tobytes()
    part = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(rows, 6)) + part(b"IEND", b""))


def missed_by(mm, seed):
    """The same draw as run.py's trials."""
    rng = np.random.default_rng([seed, 11])
    a = rng.uniform(0, 2 * math.pi)
    return (mm * run.MM * math.cos(a), mm * run.MM * math.sin(a)), math.radians(run.fact("error", "turn")) * mm * rng.uniform(-1, 1)


def trial(out, arm, way, mm, seed, how, to):
    place = json.load(open(os.path.join(out, f"reach-{arm}.json")))
    shift, turn = missed_by(mm, seed)
    t = run.Trial(arm, place, way, shift, turn, seed, None, 0.05)
    row = t.run(how)
    row.update({"mm": mm, "seed": seed})
    name = f"{arm}-{way}-{mm:g}-{seed}-{how}"
    os.makedirs(to, exist_ok=True)
    run.write(os.path.join(to, name + ".json"), {"rows": [row]})
    d = mujoco.MjData(t.m)
    lids = [f for f in t.frames if f[2] == "vac"]
    low = min(range(len(lids)), key=lambda k: (round(float(lids[k][1][t.m.joint("lid").qposadr[0] + 2]), 4) if lids[k][0] > 3 else 9, k))
    marks = {"carry": lids[int(len(lids) * 0.45)], "down": lids[low]}
    if how == "full" and row["lid"] == "placed":
        drives = [f for f in t.frames if f[2] == "drv"]
        marks["screw"], marks["done"] = drives[int(len(drives) * 0.55)], drives[-1]
    for mark, (when, q, tool) in marks.items():
        t.tool_is(tool)
        d.qpos[:] = q
        mujoco.mj_forward(t.m, d)
        for cam in (("cell", "near") if mark != "down" else ("cell", "side")):
            red = row["side_push"].split(" on ") if cam == "side" and row["lid"] == "stopped high" else ()
            png(os.path.join(to, f"{name}-{mark}-{cam}.png"), draw(t.m, d, cam, clear=cam == "side", red=red))
    print(name, row["lid"], row["stopped_mm"], [s["turns"] for s in row["screws"]], {k: round(v[0], 2) for k, v in marks.items()})


def board(out, to):
    """The board at three places on the path that the search found, past the panel connectors."""
    import board as b
    m, mid = b.model(True)
    d = mujoco.MjData(m)
    path = json.load(open(os.path.join(out, "board-in.json")))["connectors fitted"]["path_y_z_tilt"]
    steep = [k for k, p in enumerate(path) if abs(p[2]) == max(abs(q[2]) for q in path)]
    os.makedirs(to, exist_ok=True)
    for mark, k in (("above", 0), ("tilted", steep[-1]), ("seated", len(path) - 1)):
        y, z, a = path[k]
        a = math.radians(a)
        d.qpos[:7] = [mid[0] * run.MM, (mid[1] + y) * run.MM, (mid[2] + z) * run.MM, math.cos(a / 2), math.sin(a / 2), 0, 0]
        mujoco.mj_forward(m, d)
        png(os.path.join(to, f"board-{mark}.png"), draw(m, d, "board", clear=True, nest=np.zeros(3)))
        print("board", mark, path[k])


if __name__ == "__main__":
    a = sys.argv[2:]
    if sys.argv[1] == "trial":
        trial(a[0], a[1], a[2], float(a[3]), int(a[4]), a[5], a[6])
    elif sys.argv[1] == "board":
        board(a[0], a[1])
