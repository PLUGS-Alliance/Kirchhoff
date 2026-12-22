"""Any robot at the cell's bench: cell/build.py's build and teardown, done by a robot that is only a file.

A robot is worlds/robots/ID.json (cell/robot.py writes it, worlds/robots/README.md explains it): one or two hands, each a
chain of joints from the body to the wrist. This file puts it at a bench, gives each hand its tools, and runs the same
steps with the same contacts, forces and bars as the second round. It writes what happened and judges nothing: the Rattle
crate cell/ does that.

What it adds to cell/build.py:
- two hands. The left holds the lid's cups, the right the board's cups, the screwdriver and the gripper. A robot with one
  hand holds them all, one after another, as before.
- the robot's own error: at each new place the hand stands a set distance from where the robot believes it stands, and
  the robot does not know. It can also hold its tool askew, or be soft.
- what each step asks of a hand: every place it goes to, and the push, the pull and the turning force at the wrist.
- the torque of a screw on the hand that drives it.
- how near the arms come to each other, to the robot's chest and to the bench.
Declared, and not shown here: the body stands still, the legs or wheels are not in the model, and a hand is a tool fixed
where its palm would be. No finger closes on anything.

  hands.py ROBOT REV stand OUT [SECONDS] [JOBS]            where it can stand, and how it holds its tools
  hands.py ROBOT REV run OUT MM[,MM] ERR[,ERR] N [JOBS]    the whole job: the box MM off, the robot ERR mm out by itself
  hands.py ROBOT REV needs OUT DIR                         the job done perfectly: what each step asks, and a copy before each
  CELL_WORK=vac,cup2 hands.py ROBOT REV some OUT ERR SEED STEP...     only these steps, by a robot that has no place for all
  hands.py ROBOT REV film OUT MM ERR SEED KEEP             one run again, with its states kept in the folder KEEP
  MUJOCO_GL=egl hands.py ROBOT REV draw KEEP TO [EVERY]    pictures of those states: one for each step, or one each EVERY s
  hands.py ROBOT REV sweep OUT DIR WHAT N [JOBS] [STEP...] each step again from its copy with an error: mm, lean or soft
"""
import functools, json, math, os, pickle, sys, time

ID, REV = sys.argv[1], sys.argv[2]
os.environ["CELL_REV"] = REV
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "cell"))
import robot as robots

with open(os.path.join(ROOT, "worlds/any.json")) as f:
    ANY = json.load(f)


def figure(group, name):
    row = ANY[group][name]
    return row["value"] if "value" in row else row["values"]


ROBOT = robots.load(ID)
SIDES = [s for s in ("right", "left") if s in ROBOT["hands"]]
TWO = len(SIDES) == 2 and (ROBOT["kind"] != "no robot" or bool(os.environ.get("CELL_TWO")))      # cell/pair.py asks for both perfect hands
if not TWO:
    SIDES = SIDES[:1]


def bench():
    """Where things lie for a robot that faces the box's long side: the lid's tray on its left, the board's on its right,
    the screws in front of the box. A one-handed robot keeps the second round's bench."""
    if not TWO:
        return {}
    solids = json.load(open(os.path.join(ROOT, {"A": "results/micro-inverter/product", "B": "results/micro-inverter-b/product"}[REV], "cell-solids.json")))
    (_, long), (_, wide) = [solids["lid"]["prisms"][0][k] for k in ("x", "y")]
    size, long, wide = [a / 1000 for a in solids["board"]["size"]], long / 1000, wide / 1000
    gap, front = figure("bench", "gap"), figure("bench", "stand")
    x, y = 0.28, -0.086
    return {"nest": [x, y, 0.0], "lid_tray": [x - gap - long, y, 0.0], "screw_stand": [x + long - 0.13, y - front, 0.02],
            "board_tray": [y + wide / 2, 0.02], "board_x": x + long + gap + size[0] / 2, "board_stand": [x + 0.06, y - front, 0.02]}


os.environ["CELL_BENCH"] = json.dumps(bench())
from multiprocessing import Pool
import numpy as np
import mujoco
import build                             # before run: it says which revision's box run.py reads
import run
from run import MM, NEST, TRAY, MIDDLE, LONG, WIDE, LID_TOP, LID_IN, ORDER, nums, write
from build import SAFE, BOARD_AT, HEADERS, SIZE

if bool(build.PARKS) != (REV == "B"):
    sys.exit("the box is not the revision that was asked for")

SIDE_OF = {"vac": "left" if TWO else "right", "cup2": "right", "drv": "right", "grip": "right"}
EDGE = NEST[1] - figure("bench", "edge")             # the front of the bench, for a robot that faces the box's long side
THICK = ROBOT.get("thick", 0.045)


# ---------------------------------------------------------------- the robot in the scene

def gains(links):
    """Each joint's stiffness and damping: the model's own, or by the rule in worlds/any.json where it has none or its file
    says so. CELL_GAINS=model or rule asks for the one or the other."""
    how = os.environ.get("CELL_GAINS") or ROBOT.get("gains", "model")
    return [(l["kp"], l["kv"]) if l["kp"] is not None and how == "model" else (figure("hand", "gain") * l["torque"], None) for l in links]


def body_xml(where, light=False):
    """The robot as MuJoCo text: its hands, each with its tools. `where` is a file that `stand` wrote."""
    acts = []
    out = [f'<body name="stand" pos="{nums(where["foot"])}" quat="{nums(where["turn"])}">']
    b = ROBOT.get("body")
    if b:
        w, lo, hi = b["half_wide"], b["low"], b["high"]
        out.append(f'<geom name="chest" type="box" pos="{(b["front"] - b["back"]) / 2} 0 {(lo + hi) / 2}" size="{(b["front"] + b["back"]) / 2} {w} {(hi - lo) / 2}" {run.SEEN} material="arm"/>')
        out.append(f'<geom name="head" type="sphere" pos="0.02 0 {hi + 0.16}" size="0.085" {run.SEEN} material="arm"/>')
    for side in SIDES:
        h, mount = ROBOT["hands"][side], where["hands"][side]
        links = h["links"]
        heavy = where.get("soft")
        for i, (l, (kp, kv)) in enumerate(zip(links, gains(links))):
            for v in ("torque",):
                if l[v] is None:
                    sys.exit(f"{ROBOT['id']}: {l['name']} has no {v} in its file")
            if heavy:
                kv *= math.sqrt(heavy / kp) if l["type"] == "slide" else 1.0
                kp = heavy if l["type"] == "slide" else kp
            if kv is None:
                kv = mount["kv"][i] if mount.get("kv") else 1.0        # `damped` works it out when the stance is found
            nxt = links[i + 1]["pos"] if i + 1 < len(links) else mount["flange"]["pos"]
            far, r = np.linalg.norm(nxt), THICK * (1 - 0.05 * i)
            shape = (f'<geom type="capsule" fromto="0 0 0 {nums(nxt)}" size="{r:.4g}" {run.SEEN} material="arm" mass="0"/>' if far > 0.02
                     else f'<geom type="sphere" size="{r:.4g}" {run.SEEN} material="arm" mass="0"/>')
            deg = math.degrees if l["type"] == "hinge" else float
            out.append(f'<body name="{side}link{i}" pos="{nums(l["pos"])}" quat="{nums(l["quat"])}" gravcomp="1">'
                       f'<inertial pos="{nums(l["com"])}" quat="{nums(l["iquat"])}" mass="{l["mass"]}" diaginertia="{nums(l["inertia"])}"/>'
                       f'<joint name="{side}j{i}" type="{l["type"]}" axis="{nums(l["axis"])}" range="{nums([deg(a) for a in l["range"]])}" armature="{l["armature"]}" damping="{l["damping"]}" '
                       f'frictionloss="{l["friction"]}" actuatorgravcomp="true" actuatorfrcrange="{-l["torque"]} {l["torque"]}"/>{shape}')
            acts.append(f'<position name="{side}a{i}" joint="{side}j{i}" kp="{kp}" kv="{kv:.6g}" forcerange="{-l["torque"]} {l["torque"]}"/>')
        t = mount["tools"]
        vac, drv = run.heads(t.get("vac", 0.0), t.get("drv", 0.0))
        cup2 = build.tools()[0].replace('<body name="cup2" ', f'<body name="cup2" euler="0 0 {math.degrees(t.get("cup2", 0.0)):.8g}" ')
        f = mount["flange"]
        held = [x for x, name in ((vac, "vac"), (drv, "drv"), (cup2, "cup2")) if SIDE_OF[name] == side]
        out.append(f'<body name="{"flange" if side == "right" else "flange_left"}" pos="{nums(f["pos"])}" quat="{nums(f["quat"])}" gravcomp="1">'
                   f'<inertial pos="0 0 0.03" mass="1e-4" diaginertia="1e-7 1e-7 1e-7"/><site name="{"flange" if side == "right" else "flange_left"}" size="0.001"/>{"".join(held)}</body>')
        out.append("</body>" * len(links))
    return "\n".join(out) + "</body>", "\n".join(acts)


def arm_xml(arm, base, yaw=0.0):
    return body_xml(base)


def model(arm, foot, shift, turn, fault=None, yaw=0.0):
    """cell/build.py's scene with this robot in it, and a scale for the force and the torque at each wrist."""
    run.arm_xml = arm_xml
    keep = build.tools
    xml = None
    try:
        text, fingers = keep()
        run.TOOLS = ""
        xml = run.scene(arm, foot, "nest", shift, turn, fault, yaw, build.more())
    finally:
        build.tools = keep
    xml = xml.replace('<site name="nose" pos="0 0 0" size="0.001"/>', f'{fingers}<geom name="probe" type="sphere" size="0.002" contype="2048" conaffinity="0" group="3" mass="0"/><site name="nose" pos="0 0 0" size="0.001"/>')
    feel = "".join(f'<force site="{n}"/><torque site="{n}"/>' for n in ("flange", "flange_left")[:len(SIDES)])
    xml = xml.replace("</mujoco>", f"<sensor>{feel}</sensor></mujoco>")
    m = mujoco.MjModel.from_xml_string(build.sorted_by_touch(xml))
    m.opt.enableflags |= int(mujoco.mjtEnableBit.mjENBL_SLEEP)
    return m


ASSETS = ""                                      # cell/pair.py: the shapes of its tools


def light(where):
    """The robot alone, for its own sums: quicker than the whole scene."""
    b, a = body_xml(where)
    return mujoco.MjModel.from_xml_string('<mujoco><compiler angle="degree" autolimits="true"/><asset><material name="arm"/><material name="tool"/><material name="rubber"/>' + ASSETS + '</asset>'
                                          f'<worldbody>{b}</worldbody><actuator>{a}</actuator></mujoco>')


def reach(m, side, start=None):
    links = ROBOT["hands"][side]["links"]
    return run.Reach(m, {"side": side, "links": links, "start": start if start is not None else ROBOT["hands"][side].get("start") or [0.5 * (max(l["range"][0], -2) + min(l["range"][1], 2)) for l in links]})


WORK = tuple(os.environ.get("CELL_WORK", "vac,cup2,drv").split(","))      # the tools that a stance is looked for


def park(side):
    """Where a hand waits while the other works: over its own tray. (site, place)"""
    if not TWO:
        return "drv", TRAY + MIDDLE + [0, 0, SAFE + 0.03]
    if side == "left":
        return "vac", TRAY + MIDDLE + [-0.02, 0, SAFE + 0.03]
    return "drv" if "drv" in WORK else "cup2", np.array([BOARD_AT[0], BOARD_AT[1], SAFE + 0.03])


# ---------------------------------------------------------------- where it stands

def chest(where):
    """How far each of some points is outside the robot's chest, m."""
    b = ROBOT.get("body")
    if not b:
        return lambda p: np.full(len(p), 9.0)
    R, at = robots.mat(where["turn"]), np.array(where["foot"])
    mid, half = np.array([(b["front"] - b["back"]) / 2, 0, (b["low"] + b["high"]) / 2]), np.array([(b["front"] + b["back"]) / 2, b["half_wide"], (b["high"] - b["low"]) / 2])
    return lambda p: np.linalg.norm(np.maximum(np.abs((p - at) @ R - mid) - half, 0), axis=1)


def line(d, m, side, n):
    """Points along the arm, from its upper arm to its palm, with how thick it is there."""
    ends = [d.xpos[m.body(f"{side}link{i}").id] for i in range(1, n)] + [d.xpos[m.body("flange" if side == "right" else "flange_left").id]]
    pts, thick = [], []
    for i, (a, b) in enumerate(zip(ends, ends[1:])):
        for u in (0.25, 0.5, 0.75, 1.0):
            pts.append(a + (b - a) * u)
            thick.append(THICK * (1 - 0.05 * (i + 1)))
    return np.array(pts), np.array(thick)


def room(where, d, m, side, n):
    """The least room between the arm and the bench, the box and the chest. The upper arm starts at the chest, so the
    chest counts from the elbow on."""
    p, r = line(d, m, side, n)
    over_bench = p[:, 1] > EDGE if TWO else np.ones(len(p), bool)
    low = np.where(over_bench, p[:, 2], 9.0)
    on_box = (np.abs(p[:, 0] - NEST[0] - LONG / 2) < LONG / 2 + 0.02) & (np.abs(p[:, 1] - NEST[1] - WIDE / 2) < WIDE / 2 + 0.02)
    low = low - np.where(on_box, LID_TOP + 0.02, 0.0)                       # the lid and the posts
    far = len(p) // 2
    return float(min((low - r).min(), (chest(where)(p[far:]) - r[far:]).min()))


def goals(side):
    """The places that this hand goes to, as (site, place), in the order of the job."""
    return [(t, p) for t, p, _ in timed(side)]


@functools.lru_cache(None)
def timed(side):
    """The places that this hand goes to, as (site, place, seconds from the place before), in the order of the job, with its
    waits while the other hand works. Seconds of 0: at the speed of a free move. They come from the run with no error (`needs`), because an arm of seven joints can hold its elbow in many ways,
    and which one it has at a place depends on the way that it came. Without that file, the plan's places in any order."""
    site, wait = park(side)
    path = os.path.join(ROOT, "results/cell/any", f"needs-raw-{REV}-perfect.json")
    row = json.load(open(path)) if os.path.exists(path) else {"build": [], "teardown": []}
    steps = [x for x in row["build"] + row["teardown"] if x.get("path")]
    if not steps:
        legs = [(s, p) for s, p in build.legs() if SIDE_OF[s] == side and s in WORK]
        return [(t, p, 0.0) for t, p in legs + [(site if site in WORK else legs[0][0], wait)]]
    out, away, last, began = [], False, None, 0.0
    for x in steps:
        until = None                                # the ideal hand has one place for each tool to begin from, over the lid's
        for g in x["path"]:                         # tray. This robot comes from where it is, so its way begins at the first
            t, p = "drv" if g[0] == "grip" else g[0], NEST + np.array(g[1:4]) * MM           # place that the job names
            if t != last:
                last = t
                until = next((NEST + np.array(m[1:4]) * MM for m in x["goes"] if ("drv" if m[0] == "grip" else m[0]) == t), None)
            if until is not None:
                if np.linalg.norm(p - until) > 0.002:
                    continue
                until = None
            if SIDE_OF[t] != side or t not in WORK:
                away = True
                continue
            if away and out:
                out.append((out[-1][0], None, 0.0))  # it waits here
            away = False
            out.append((t, p, began + g[4]))
        began += x["seconds"]
    todo, part = [], []
    for t, p, when in out + [(out[-1][0], None, 0.0)]:
        if p is not None:
            part.append((t, p, when))
            continue
        before = None
        for k in corners_of(part):
            u, q, then = part[k]
            todo.append((u, on_this_bench(u, q), then - before[1] if before and before[0] == u else 0.0))
            before = (u, then)
        todo.append((t, wait, 0.0))
        part = []
    return todo


def on_this_bench(tool, p):
    """A place over a tray or the screw stand, on the bench of this robot. The path is that of the ideal hand on the bench
    of one arm; for a robot with two hands the trays and the stand are elsewhere (`run.BENCH`), and the box is not."""
    if -0.05 < p[0] - NEST[0] < LONG + 0.05 and -0.05 < p[1] - NEST[1] < WIDE + 0.05:
        return p
    was = lambda group, name: np.array(group["layout"][name].get("value") or group["layout"][name]["values"])
    if tool == "cup2":
        y, z = was(build.FACTS, "board_tray")
        return p + BOARD_AT - np.array([NEST[0] + LONG / 2, y, z])
    if tool == "vac":
        return p + TRAY - was(run.CELL, "lid_tray")
    return p + run.STAND - was(run.CELL, "screw_stand")


def corners_of(places, off=0.002):
    """Which places are where the way turns: a straight line from one to the next with the same tool stays within `off` m of all
    the places between them. The path in the file has many more, because it also says when the hand is where."""
    P = np.array([x[1] for x in places])
    keep = {0, len(places) - 1} | {k for i in range(1, len(places)) if places[i][0] != places[i - 1][0] for k in (i - 1, i)}
    ends = sorted(keep)
    todo = list(zip(ends, ends[1:]))
    while todo:
        i, j = todo.pop()
        if j - i < 2:
            continue
        way, mid = P[j] - P[i], P[i + 1:j] - P[i]
        s = np.clip(mid @ way / max(way @ way, 1e-12), 0, 1)
        far = np.linalg.norm(mid - s[:, None] * way, axis=1)
        k = int(far.argmax())
        if far[k] > off:
            keep.add(i + 1 + k)
            todo += [(i, i + 1 + k), (i + 1 + k, j)]
    return sorted(keep)


def corners(side):
    """A few of them, far apart, to throw a bad stance out quickly."""
    by = {}
    for s, p in goals(side):
        by.setdefault(s, []).append(p)
    out = []
    for s, ps in by.items():
        ps = np.array(ps)
        for way in ([1, 1, 0], [1, -1, 0], [-1, 1, 0], [-1, -1, 0], [0, 0, 1], [0.3, 0.3, -1]):
            p = ps[np.argmax(ps @ np.array(way))]
            if not any(s == t and np.allclose(p, q) for t, q in out):
                out.append((s, p))
    return out


def try_reach(r, site, p, start, tries, rng):
    """One arm to one place, from a posture or from others drawn near it."""
    for k in range(tries):
        q = start if k == 0 else np.clip(r.rest + rng.normal(0, 0.7, r.n), r.lo, r.hi)
        for _ in range(9):
            q, far, lean = r.solve(site, p, 0.0, q, 5, 0.03)
            if far < 1.5e-4 and lean < 1.5e-3:
                return q
    return None


def hold(side, tilt, about):
    """How a hand holds its tools: the tool's own axis is `tilt` off the way the forearm points, towards `about` round it."""
    palm = ROBOT["hands"][side]["palm"]
    w = ROBOT["hands"][side]["wrist"]
    f = np.array(palm["forward"], float)
    u = np.cross(f, [0.0, 1.0, 0.0] if abs(f[1]) < 0.9 else [1.0, 0, 0])
    u /= np.linalg.norm(u)
    z = f * math.cos(tilt) + (u * math.cos(about) + np.cross(f, u) * math.sin(about)) * math.sin(tilt)
    x = np.cross(np.cross(z, f if abs(z @ f) < 0.95 else u), z)
    x /= np.linalg.norm(x)
    R = robots.mat(w["quat"])
    return np.array(w["pos"]) + R @ (f * palm["reach"]), R @ np.column_stack([x, np.cross(z, x), z])


def turns(axis, a):
    """A turn about a fixed axis by each of many angles."""
    k = np.array(axis, float)
    K = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    return np.eye(3) + np.sin(a)[:, None, None] * K + (1 - np.cos(a))[:, None, None] * (K @ K)


class Crowd:
    """Many copies of one arm at once, each on its own body and with its own tool, sent to the same place."""

    def __init__(self, side, foot, turn, at, how):
        links = ROBOT["hands"][side]["links"]
        self.links = [(np.array(l["pos"]), robots.mat(l["quat"]), l["axis"]) for l in links]
        self.lo, self.hi = np.array([l["range"][0] for l in links]), np.array([l["range"][1] for l in links])
        self.foot, self.turn, self.at, self.how = foot, turn, at, how        # body in the shop; tool's tip on the last link

    def pose(self, q):
        p, R, spots, axes = self.foot, self.turn, [], []
        for i, (pos, Q, axis) in enumerate(self.links):
            p = p + R @ pos
            R = R @ Q
            axes.append(R @ np.array(axis, float))
            spots.append(p)
            R = R @ turns(axis, q[:, i])
        return np.stack(spots, 1), np.stack(axes, 1), p + np.einsum("nij,nj->ni", R, self.at), R @ self.how

    def go(self, goal, q, rounds=45):
        """Each arm's angles for the goal, tool straight down, and which of them are there."""
        mid = 0.5 * (self.lo + self.hi)
        for k in range(rounds + 1):
            spots, axes, tip, R = self.pose(q)
            W = run.DOWN @ np.swapaxes(R, 1, 2)
            w = 0.5 * np.stack([W[:, 2, 1] - W[:, 1, 2], W[:, 0, 2] - W[:, 2, 0], W[:, 1, 0] - W[:, 0, 1]], 1)
            ang = np.arccos(np.clip((np.trace(W, axis1=1, axis2=2) - 1) / 2, -1, 1))
            n = np.linalg.norm(w, axis=1)
            w = np.where(n[:, None] > 1e-9, w / np.maximum(n, 1e-9)[:, None] * ang[:, None], np.where(ang[:, None] > 1, [[ang.max(), 0, 0]], 0.0))
            e = goal - tip
            if k == rounds:
                return q, (np.linalg.norm(e, axis=1) < 3e-4) & (ang < 3e-3), spots, tip
            J = np.concatenate([np.cross(axes, tip[:, None] - spots), 0.3 * axes], 2).swapaxes(1, 2)
            A = J @ J.swapaxes(1, 2) + 1e-5 * np.eye(6)
            back = 0.03 * (mid - q)
            want = np.concatenate([np.clip(e, -0.1, 0.1), 0.3 * w], 1) - np.einsum("nij,nj->ni", J, back)
            q = np.clip(q + np.clip(back + np.einsum("nji,nj->ni", J, np.linalg.solve(A, want[..., None])[..., 0]), -0.4, 0.4), self.lo, self.hi)


def crowd_room(spots, palm, foot, turn):
    """The least room of each arm, from its elbow to its palm, to the bench, the box and the chest."""
    b = ROBOT["body"]
    p = np.concatenate([spots[:, 3:], palm[:, None]], 1)
    p = np.concatenate([p, 0.5 * (p[:, 1:] + p[:, :-1])], 1)
    low = np.where(p[..., 1] > EDGE, p[..., 2], 9.0)
    on_box = (np.abs(p[..., 0] - NEST[0] - LONG / 2) < LONG / 2 + 0.02) & (np.abs(p[..., 1] - NEST[1] - WIDE / 2) < WIDE / 2 + 0.02)
    low = low - np.where(on_box, LID_TOP + 0.02, 0.0)
    mid, half = np.array([(b["front"] - b["back"]) / 2, 0, (b["low"] + b["high"]) / 2]), np.array([(b["front"] + b["back"]) / 2, b["half_wide"], (b["high"] - b["low"]) / 2])
    own = np.einsum("nji,nkj->nki", turn, p - foot[:, None])
    out = np.linalg.norm(np.maximum(np.abs(own - mid) - half, 0), axis=2)
    return np.minimum(low.min(1), out.min(1)) - THICK


STEADY = 0.1                                     # s: a joint's steady load is its torque smoothed over this time
TIP = {"vac": [0, 0, 0.075], "cup2": [0, 0, run.NOSE], "drv": [0, 0, run.NOSE]}      # a tool's tip, in the tool's own frame


def palm_off(t):
    """From a tool's tip up to the palm that holds it, for a tool that hangs straight down."""
    return -run.DOWN @ np.array(TIP[t], float)


def crowd(rng, stances, ways, near=None):
    """Draws places for the body, and for each some ways for each hand to hold each of its tools. Gives the best of them."""
    hands = ROBOT["hands"]
    mid = sum(np.array(h["links"][0]["pos"]) for h in hands.values()) / 2
    if near:
        drawn = np.array(near["drawn"]) + rng.normal(0, 1, (stances, 5)) * [0.03, 0.04, 0.02, 0.08, 0.08]
    else:
        drawn = np.column_stack([rng.uniform(0.1, 0.55, stances), rng.uniform(0.08, 0.65, stances), rng.uniform(-0.15, 0.15, stances), rng.uniform(0, 0.8, stances), rng.uniform(-0.5, 0.5, stances)])
    drawn[:, 3] = np.clip(drawn[:, 3], 0, ROBOT["body"]["lean_most"] * 0.95)
    R = turns([0, 0, 1], math.pi / 2 + drawn[:, 4]) @ turns([0, 1, 0], drawn[:, 3])
    foot = np.column_stack([NEST[0] + LONG / 2 + drawn[:, 2], NEST[1] - drawn[:, 0], drawn[:, 1]]) - R @ mid
    score, picks = np.zeros((stances, 2)), [{} for _ in range(stances)]
    score[:, 1] = 9.0
    for s in SIDES:
        if near:
            tilt, about = [near["hands"][s]["way"][k] + rng.normal(0, 0.2, ways) for k in (0, 1)]
        else:
            tilt, about = rng.uniform(0, 1.8, ways), rng.uniform(0, 2 * math.pi, ways)
        mounts = [hold(s, t, a) for t, a in zip(tilt, about)]
        at, how = np.array([m[0] for m in mounts]), np.array([m[1] for m in mounts])
        per = np.zeros((stances, ways, 2))
        per[..., 1] = 9.0
        spins, starts = {}, {}
        for t in [t for t in ("vac", "cup2", "drv") if SIDE_OF[t] == s and t in WORK]:
            spin = 8 if not near else 4
            goals_ = [p for q, p in corners(s) if q == t]
            turn = (near["hands"][s]["tools"][t] + rng.normal(0, 0.3, (stances, ways, spin))) if near else rng.uniform(0, 2 * math.pi, (stances, ways, 1)) + np.arange(spin) * 2 * math.pi / spin
            i, j, k = [x.ravel() for x in np.indices(turn.shape)]
            Rt = how[j] @ turns([0, 0, 1], turn[i, j, k])
            tip = at[j] + Rt @ np.array(TIP[t], float)
            n, spare = np.zeros(len(i)), np.full(len(i), 9.0)
            q = np.tile(0.5 * (np.array([l["range"][0] for l in hands[s]["links"]]) + [l["range"][1] for l in hands[s]["links"]]), (len(i), 1))
            q += rng.normal(0, 0.3, q.shape)
            live = np.arange(len(i))
            first = q.copy()
            for g, goal in enumerate(goals_):
                if not len(live):
                    break
                c = Crowd(s, foot[i[live]], R[i[live]], tip[live], Rt[live])
                qq, there, spots, where_ = c.go(goal, q[live], 45 if g == 0 else 25)
                palm = where_ + palm_off(t)
                spare[live] = np.minimum(spare[live], np.minimum(np.minimum(qq - c.lo, c.hi - qq).min(1), 3 * crowd_room(spots, palm, foot[i[live]], R[i[live]])))
                q[live] = qq
                good = there & (spare[live] > 0)
                live = live[good]
                n[live] += 1
                if g == 0:
                    first = q.copy()
            value = (n + np.clip(spare, 0, 0.9) * (n == len(goals_))).reshape(turn.shape)
            top = value.argmax(2)
            pick = np.take_along_axis(value, top[..., None], 2)[..., 0]
            flat = np.ravel_multi_index((*np.indices(top.shape), top), turn.shape)
            per[..., 0] += np.floor(pick) / len(goals_)
            per[..., 1] = np.minimum(per[..., 1], np.where(n[flat] == len(goals_), spare[flat], 0))
            spins[t], starts[t] = turn.ravel()[flat], first[flat]
        value = per[..., 0] + 0.9 * np.clip(per[..., 1], 0, 1)
        few = np.argsort(-value, axis=1)[:, :5]
        aa, ww = np.repeat(np.arange(stances), few.shape[1]), few.ravel()
        fine = per[aa, ww, 0] > len(spins) - 1e-6
        done, spare = np.zeros(len(aa)), np.zeros(len(aa))
        start = starts[list(starts)[-1]][aa, ww].copy()
        if fine.any():
            f = np.nonzero(fine)[0]
            done[f], spare[f] = crowd_follow(s, foot[aa[f]], R[aa[f]], at[ww[f]], how[ww[f]], {t: spins[t][aa[f], ww[f]] for t in spins}, start[f].copy())
        rank = (per[aa, ww, 0] + 2 * done + 0.9 * np.clip(spare, 0, 1) * (done > 1 - 1e-9)).reshape(few.shape)
        k = rank.argmax(1)
        w, flat = few[np.arange(stances), k], np.arange(stances) * few.shape[1] + k
        score[:, 0] += per[np.arange(stances), w, 0] + 2 * done[flat]
        score[:, 1] = np.minimum(score[:, 1], np.where(done[flat] > 1 - 1e-9, spare[flat], 0))
        for a in range(stances):
            picks[a][s] = {"way": [float(tilt[w[a]]), float(about[w[a]])], "flange": {"pos": [float(x) for x in at[w[a]]], "quat": [float(x) for x in robots.quat(how[w[a]])]},
                           "tools": {t: float(spins[t][a, w[a]]) for t in spins}, "start": [float(x) for x in start[flat[a]]], "corners": round(float(per[a, w[a], 0]), 3), "plan": round(float(done[flat[a]]), 3)}
    order = np.lexsort((-score[:, 1], -score[:, 0].round(6)))
    return [({"robot": ID, "rev": REV, "drawn": [float(x) for x in drawn[a]], "turn": [float(x) for x in robots.quat(R[a])], "foot": [float(x) for x in foot[a]], "hands": picks[a]}, float(score[a, 0]), float(score[a, 1])) for a in order]


def crowd_follow(side, foot, R, at, how, spins, q):
    """Many arms along the whole plan in steps of 20 mm: the share of its moves that each follows, and its least room."""
    todo = goals(side)
    todo = todo[-1:] + todo                          # it starts and ends where it waits
    n = len(q)
    live, done, spare, tool, here = np.arange(n), np.zeros(n), np.full(n, 9.0), None, None
    for t, p in todo:
        if t != tool:                               # up, and another tool
            goalsnow = [np.array([*(here[:2] if here is not None else p[:2]), max(SAFE, p[2] if here is None else here[2])])]
            Rt = how @ turns([0, 0, 1], spins[t])
            tip, tool, first = at + Rt @ np.array(TIP[t], float), t, True
            here = goalsnow[0]
        else:
            first = False
        path = [here] if first else []
        for w in build.over(here, p):
            k = max(1, int(np.linalg.norm(w - here) / 0.02))
            path += [here + (w - here) * (i + 1) / k for i in range(k)]
            here = w
        for i, g in enumerate(path):
            if not len(live):
                return done / len(todo), spare
            c = Crowd(side, foot[live], R[live], tip[live], Rt[live])
            q[live], there, spots, palm = c.go(g, q[live], 40 if first and i == 0 else 5)
            palm = palm + palm_off(t)
            spare[live] = np.minimum(spare[live], np.minimum(np.minimum(q[live] - c.lo, c.hi - q[live]).min(1), 3 * crowd_room(spots, palm, foot[live], R[live])))
            live = live[there & (spare[live] > 0)]
        done[live] += 1
    return done / len(todo), spare


def whole(where):
    """Whether each hand follows its whole plan in small steps, from one place to the next, and the least room on the way."""
    m = light(where)
    worst, said = 9.0, {}
    for s in SIDES:
        todo, best = goals(s), None
        for k in range(4):                          # an arm can get to its first place with its elbow in more ways than one
            r = reach(m, s, where["hands"][s]["start"])
            q = try_reach(r, todo[-1][0], todo[-1][1], r.rest if k == 0 else 0.5 * (r.lo + r.hi) + np.random.default_rng(k).normal(0, 0.8, r.n).clip(-1.5, 1.5), 6, np.random.default_rng(3 + k))
            if q is None:
                continue
            r.rest, spare = q, [9.0]                 # a run keeps the elbow near where it began, and so does this

            def see(r_):
                spare[0] = min(spare[0], room(where, r_.d, m, s, r_.n))
                return 9.0
            done, joint, _ = build.follow(r, 0.0, q, todo[-1:] + todo, see)
            if done > len(todo) and joint > 0.02 and spare[0] > 0:
                done, joint = rehearse(r, q, timed(s), see)
            got = (done, min(joint, 3 * spare[0]), joint, spare[0], q)
            if best is None or got[:2] > best[:2]:
                best = got
            if done > len(todo) and got[1] > figure("hand", "accept"):
                break
        if best is None:
            said[s], worst = [0, len(todo)], min(worst, 0.0)
            continue
        said[s], worst = [max(0, best[0] - 1), len(todo)], min(worst, best[1])
        where["hands"][s].update({"start": [float(a) for a in best[4]], "joint_room_rad": round(best[2], 3), "clear_mm": round(best[3] * 1000, 1)})
    return said, worst


def rehearse(r, q, todo, see):
    """The whole way of one hand as a run makes it, tick by tick and in the job's own time, with no physics: how many of its
    moves it follows, plus one for the start, and the least room to a joint's end stop. A coarser look had passed a place
    from which the shoulder came to its stop in the run."""
    site, at, least, count = todo[0][0], todo[-1][1], 9.0, 0          # a run begins with the first tool in the hand
    q, far, lean = r.solve(site, at, 0.0, q, 200, 0.002)
    tick = run.ROUNDS * run.DT
    for done, (to, p, seconds) in enumerate(todo):
        if to != site:                              # up, and another tool
            ways = [(site, np.array([at[0], at[1], max(SAFE, at[2])]), 0.0), (to, p, 0.0)]
        else:
            ways = [(to, p, seconds)]
        for t, w, sec in ways:
            if t != site:
                r.d.qpos[r.adr] = q
                mujoco.mj_kinematics(r.m, r.d)
                site, at = t, r.d.site_xpos[r.m.site(t).id].copy()
                q, far, lean = r.solve(site, at, 0.0, q, 60, 0.002)      # the wrist turns to the new tool, slowly in a run
            for goal in ([w] if sec else build.over(at, w)):
                n = max(1, int((sec or np.linalg.norm(goal - at) / 0.6) / tick))
                for k in range(n):
                    q, far, lean = r.solve(site, at + (goal - at) * (k + 1) / n, 0.0, q, 2, 0.002)
                    least, count = min(least, float(np.min(np.minimum(q - r.lo, r.hi - q)))), count + 1
                    if far > 2e-4 or lean > 2e-3:
                        return done, least
                    if count % 10 == 0:
                        see(r)
                at = goal
    return len(todo) + 1, least


BOTH = None                                      # cell/pair.py: the room between two arms that work at once


def stand(out, seconds=50, jobs=6, name=None):
    """Looks for a stance at random and then around the best one. Writes what it found, and what it could not reach."""
    global SIDES
    part = "" if len(WORK) == 3 else "-" + "+".join(WORK)
    path, t0, best, seed = os.path.join(out, name or f"stand-{REV}-{ID}{part}.json"), time.time(), None, 0
    SIDES = [s for s in SIDES if any(SIDE_OF[t] == s for t in WORK)]
    if not TWO:
        side = ROBOT["hands"]["right"]
        foot = [0.0, 0.05, 0.0] if ID != "perfect" else [0.0, 0.0, 0.0]
        turn = json.load(open(os.path.join(ROOT, f"results/cell/build/place-{REV}-{ID}.json"))) if ID != "perfect" else {"tool_turn": 0.0, "start": side["start"]}
        where = {"robot": ID, "rev": REV, "foot": foot, "turn": [1, 0, 0, 0], "hands": {"right": {"flange": side["wrist"], "tools": {t: turn["tool_turn"] if t != "cup2" else 0.0 for t in ("vac", "drv", "cup2")}, "start": turn["start"]}}}
        write(path, damped(where))
        return
    rng, full = np.random.default_rng(int(os.environ.get("CELL_SEED", 5))), sum(len({q for q, _ in corners(s)}) + 2 for s in SIDES)
    ahead = []
    while time.time() - t0 < seconds:
        near = ahead[rng.integers(0, min(3, len(ahead)))][0] if ahead and time.time() - t0 > 0.4 * seconds else None
        new = crowd(rng, 24 if near else 40, 6 if near else 10, near)[:12 if BOTH else 4]
        ahead += [(w, got, min(least, 3 * BOTH(w)) if got > 0.99 * full else least) for w, got, least in new] if BOTH else new
        ahead.sort(key=lambda x: (-round(x[1], 6), -x[2]))
        ahead, seed = ahead[:12], seed + (24 if near else 40)
    for where, got, least in ahead:                  # the best of them that also follows the whole plan
        said, worst = whole(where) if got > 0.8 * full else ({}, 0.0)
        if BOTH and said:                            # two hands at work at once need room from each other
            both = BOTH(where)
            where["both_mm"], worst = round(both / MM, 1), min(worst, 3 * both)
        where.update({"found": [round(got, 2), full], "followed": said, "least_room": round(worst, 3)})
        value = (got, sum(a for a, _ in said.values()), worst)
        if best is None or value > best[1]:
            best = (where, value)
        if said and all(a == b for a, b in said.values()) and worst > figure("hand", "accept") or time.time() - t0 > 1.5 * seconds:
            break
    where = damped(best[0]) if best[0]["followed"] else best[0]
    where["looked_at"] = seed
    if os.path.exists(path):                        # an earlier look may have found a better place
        old = json.load(open(path))
        if value_of(old) >= value_of(where):
            print(ID, REV, "the place found before is as good:", old["followed"], old["least_room"])
            return
    write(path, where)
    print(ID, REV, "looked at", seed, "| found", where["found"], "| followed", where["followed"], "| room", where["least_room"], "| drawn", [round(a, 3) for a in where["drawn"]],
          "|", {s: (h["corners"], h["plan"], h.get("joint_room_rad"), h.get("clear_mm"), [round(a, 2) for a in h["way"]]) for s, h in where["hands"].items()}, round(time.time() - t0), "s", flush=True)


def value_of(where):
    """How good a stance is: how much of the plan each hand follows, then the least room."""
    said = where.get("followed") or {}
    return (sum(a == b for a, b in said.values()), sum(a for a, _ in said.values()), where["least_room"], where["found"][0])


def damped(where):
    """The damping for joints whose model has none: critical, for the arm's own weight at the start."""
    for s in SIDES:
        links = ROBOT["hands"][s]["links"]
        if any(kv is None for _, kv in gains(links)):
            m = light(where)
            d = mujoco.MjData(m)
            r = reach(m, s, where["hands"][s]["start"])
            d.qpos[r.adr] = r.rest
            mujoco.mj_forward(m, d)
            M = np.zeros((m.nv, m.nv))
            mujoco.mj_fullM(m, d, M)
            where["hands"][s]["kv"] = [round(2 * math.sqrt(kp * M[j, j]), 4) for j, (kp, _) in zip(r.dof, gains(links))]
    return where


# ---------------------------------------------------------------- the trial

class Hands(build.Build):
    """cell/build.py's build and teardown by this robot. A hand that is not at work keeps still where it waits."""

    KEPT = ("r", "q", "before", "slow", "at", "site", "n", "limit", "peak", "load", "most", "act", "astray", "goal", "left_from", "tilt", "tilt_from", "tilt_goal")

    def __init__(self, where, sense, shift, turn, seed, err=0.0, lean=0.0, fault=None, film=None):
        self.where, self.err, self.askew = where, err * MM, math.radians(lean)
        self.draws = np.random.default_rng([seed, 77])
        self.works, self.hand, self.held, self.torque_on = None, {}, {}, 0.0
        self.goal, self.left_from = np.zeros(3), np.zeros(3)
        self.tilt, self.tilt_from, self.tilt_goal = np.zeros(3), np.zeros(3), np.zeros(3)
        self.felt, self.sum, self.count = np.zeros(4), np.zeros(6 * len(SIDES)), 0
        self.near = {}
        self.moves, self.snaps, self.track, self.grips = [], None, [], {}
        super().__init__(ID, {"foot": where, "tool_turn": 0.0, "start": []}, sense, shift, turn, seed, fault, film)

    @staticmethod
    def made(arm, foot, way, shift, turn, fault, yaw):
        return model(arm, foot, shift, turn, fault, yaw)

    # -- two hands
    def arm_of(self, m, arm):
        self.light = light(self.where)
        first = "left" if TWO else "right"
        for s in SIDES:
            self.hand[s] = {"r": reach(self.light, s, self.where["hands"][s]["start"])}
        self.works = first
        return self.hand[first]["r"]

    def stand(self, place):
        m, d = self.m, self.d
        for s in SIDES:
            r = self.hand[s]["r"]
            site, p = park(s)
            if not TWO:
                site, p = "vac", TRAY + MIDDLE + [0, 0, LID_TOP + 0.05]
            q, far, lean = r.solve(site, p, 0.0, r.rest, 200, 0.002)
            if far > 2e-4 or lean > 2e-3:
                raise RuntimeError(f"the {s} hand does not start where the plan does: {far / MM:.1f} mm away")
            act = [m.actuator(f"{s}a{i}").id for i in range(r.n)]
            # the light model counts its joints as its own; the scene has them elsewhere
            r.there = [m.joint(j).qposadr[0] for j in r.joints], [m.joint(j).dofadr[0] for j in r.joints]
            self.hand[s] = {"r": r, "q": q, "before": q.copy(), "slow": np.zeros(r.n), "at": p.copy(), "site": site, "n": r.n, "limit": m.jnt_actfrcrange[[m.joint(j).id for j in r.joints], 1],
                            "peak": np.zeros(r.n), "load": np.zeros(r.n), "most": np.zeros(r.n), "act": act, "astray": np.zeros(3), "goal": np.zeros(3), "left_from": np.zeros(3),
                            "tilt": np.zeros(3), "tilt_from": np.zeros(3), "tilt_goal": np.zeros(3)}
            d.qpos[r.there[0]], d.ctrl[act] = q, q
            self.held[s] = "vac" if s == "left" or not TWO else "drv"
        self.pick(self.works, keep=False)
        self.tool_is(self.held[self.works])

    def begin(self, place):
        if TWO:
            self.pick("right")
            self.tool_is("drv")
        else:                                       # as the second round starts
            self.tool_is("drv")
            self.site = "drv"
            self.q, far, lean = self.r.solve("drv", park("right")[1], 0.0, self.q, 200, 0.002)
            if far > 2e-4 or lean > 2e-3:
                raise RuntimeError(f"the hand does not start where the plan does: {far / MM:.1f} mm away")
            self.at, self.before = self.r_now("drv"), self.q.copy()
            self.d.qpos[self.r.there[0]], self.d.ctrl[self.act] = self.q, self.q

    def pick(self, side, keep=True):
        """The work goes on with this hand."""
        if keep:
            self.hand[self.works] = {k: getattr(self, k) for k in self.KEPT}
        self.works = side
        for k, v in self.hand[side].items():
            setattr(self, k, v)

    def tool_is(self, which):
        side = SIDE_OF[which]
        if side != self.works:
            self.pick(side)
        super().tool_is(which)
        self.held[side] = which
        m = self.m
        for s, tool in self.held.items():            # what the other hand holds stays in it
            if s == side:
                continue
            b = m.body("drv" if tool == "grip" else tool).id
            m.body_mass[b] = {"vac": run.CELL["vacuum"]["tool_mass"]["value"], "drv": run.CELL["driver"]["tool_mass"]["value"], "cup2": 0.5, "grip": 0.9}[tool]
            for g in range(m.ngeom):
                name = m.geom(g).name
                if m.geom_bodyid[g] == b or (tool in ("drv", "grip") and m.geom_bodyid[g] == self.nose_id()):
                    if name != "probe" and (name.startswith("finger") == (tool == "grip") or name == "drv_can"):
                        m.geom_rgba[g, 3], m.geom_group[g] = 1.0, 0

    def nose_id(self):
        return self.m.body("nose").id

    def take(self, which):
        side = SIDE_OF[which]
        if self.ready and side != self.works:
            if self.at[2] < SAFE - 0.001:
                self.go(self.site, [*self.at[:2], SAFE], 0.6)
            site, p = park(self.works)
            self.go(self.site, p, 0.6)               # out of the other's way
            self.pick(side)
        super().take(which)

    # -- the robot's own error
    def set_out(self, way):
        if (self.err or self.askew) and np.hypot(way[0], way[1]) > figure("error", "fresh"):
            a = self.draws.uniform(0, 2 * math.pi)
            self.left_from = self.astray.copy()
            self.goal = self.err * np.array([math.cos(a), math.sin(a), self.draws.uniform(-1, 1)])
            if self.askew:
                b = self.draws.uniform(0, 2 * math.pi)
                self.tilt_from, self.tilt_goal = self.tilt.copy(), self.askew * np.array([math.cos(b), math.sin(b), 0.0])
        else:
            self.left_from = self.goal = self.astray.copy()
            self.tilt_from = self.tilt_goal = self.tilt.copy()

    def on_the_way(self, u):
        self.astray = self.left_from + (self.goal - self.left_from) * u
        if self.askew:                              # it comes on over the move: put on at once, it throws what the tool carries
            self.tilt = self.tilt_from + (self.tilt_goal - self.tilt_from) * u
            k = np.linalg.norm(self.tilt)
            self.r.lean = turns(list(self.tilt / k), np.array([k]))[0] if k > 1e-9 else None

    def go(self, site, p, speed):
        self.moves.append([self.tool, *[round(float(a) / MM, 2) for a in np.array(p, float) - NEST], speed])
        super().go(site, p, speed)

    # -- what the hand feels
    def twist(self, torque):
        self.torque_on = torque

    def forces(self):
        super().forces()
        if self.ready:
            if not HEADERS:
                self.d.xfrc_applied[self.drv] = 0
            self.d.xfrc_applied[self.drv, 5] += self.torque_on

    def after(self):
        super().after()
        self.sum += self.d.sensordata
        self.count += 1

    def look(self):
        super().look()
        if self.count:
            k = 0 if self.works == "right" else 6
            f, t = (self.sum / self.count)[k:k + 3], (self.sum / self.count)[k + 3:k + 6]
            now = np.array([abs(f[2]), math.hypot(f[0], f[1]), abs(t[2]), math.hypot(t[0], t[1])])
            self.felt = np.maximum(self.felt, now)
            if self.snaps is not None:
                self.track.append((self.d.time, *((self.at - NEST) / MM), float(self.holding()), float(now[0]), self.tool, math.degrees(self.yaw[self.site])))
            self.sum[:], self.count = 0, 0
        if TWO:
            p = {s: line(self.d, self.m, s, self.hand[s]["r"].n if s != self.works else self.r.n) for s in SIDES}
            a, b = p["right"], p["left"]
            gap = np.linalg.norm(a[0][:, None] - b[0][None], axis=2) - a[1][:, None] - b[1][None]
            self.near["arms"] = min(self.near.get("arms", 9e3), round(float(gap.min()) * 1000, 1))
            self.near["bench or chest"] = min(self.near.get("bench or chest", 9e3), round(room(self.where, self.d, self.m, self.works, self.n) * 1000, 1))

    def note(self, step, did, why, t0, **more):
        super().note(step, did, why, t0, **more, hand=self.works, felt={"along_n": round(float(self.felt[0]), 1), "across_n": round(float(self.felt[1]), 1), "twist_nm": round(float(self.felt[2]), 2), "bend_nm": round(float(self.felt[3]), 2)},
                     torque_share=round(float(self.peak.max()), 3), steady_share=round(float(self.most.max()), 3), near_mm=dict(self.near), moves=len(self.moves))
        if self.snaps is not None:
            self.steps[-1].update(goes=self.moves, path=thin(self.track))
        self.track = []
        self.moves, self.near, self.felt = [], {}, np.zeros(4)
        for h in (*self.hand.values(), self.__dict__):
            for k in ("peak", "most"):
                if k in h:
                    h[k] = np.zeros(len(h[k]))

    def holding(self):
        """Whether the tool at work has something in it."""
        if self.tool in ("vac", "cup2"):
            return (self.cups if self.tool == "vac" else self.cup_board) is not None
        if self.tool not in self.grips:
            self.grips[self.tool] = [e for e in range(self.m.neq) if self.m.equality(e).name.startswith("take" if self.tool == "grip" else "grip")]
        return any(self.d.eq_active[e] for e in self.grips[self.tool])

    # -- the whole of it
    def go_on(self, name, act):
        if self.snaps is not None and not self.stuck:
            self.keep(name)
        return super().go_on(name, act)

    def keep(self, name):
        with open(os.path.join(self.snaps, f"{REV}-{name.replace(' ', '-').replace(',', '')}.pkl"), "wb") as f:
            snaps, self.snaps = self.snaps, None
            pickle.dump(self, f)
            self.snaps = snaps

    def report(self, t):
        return {**super().report(t), "robot": ID, "err_mm": self.err / MM, "lean_deg": round(math.degrees(self.askew), 3)}


def thin(track, off=0.3):
    """A track's points that matter: where the tool takes hold or lets go, and enough others that a hand which goes from
    point to point at an even speed is never more than `off` mm from where the track has it at that moment. Each point:
    tool, x, y, z mm, seconds from the step's start, 1 while the tool holds something, the push along the tool in N, the
    tool's turn from the box in degrees."""
    if not track:
        return []
    P = np.array([[p[1], p[2], p[3], p[0] - track[0][0]] for p in track])
    keep = {0, len(track) - 1} | {k for i in range(1, len(track)) if track[i][4] != track[i - 1][4] or track[i][6] != track[i - 1][6] for k in (i - 1, i)}
    todo = list(zip(sorted(keep), sorted(keep)[1:]))
    while todo:
        a, b = todo.pop()
        if b - a < 2:
            continue
        u = np.linspace(0, 1, b - a + 1) if P[b, 3] == P[a, 3] else (P[a:b + 1, 3] - P[a, 3]) / (P[b, 3] - P[a, 3])
        far = np.linalg.norm((P[a:b + 1] - P[a] - u[:, None] * (P[b] - P[a]))[:, :3], axis=1)
        k = int(far.argmax())
        if far[k] > off:
            keep.add(a + k)
            todo += [(a, a + k), (a + k, b)]
    return [[track[k][6], *[round(float(v), 2) for v in track[k][1:4]], round(track[k][0] - track[0][0], 2), int(track[k][4]), round(track[k][5], 1), round(track[k][7], 1)] for k in sorted(keep)]


# the scene's joints are not where the light model's are: every read of the real arm goes through these
def _step(self, rounds=1):
    """cell/run.py's step, with the real arm's joints read from the whole scene."""
    m, d = self.m, self.d
    for _ in range(rounds):
        if self.ready:
            self.rouse()
        self.q, self.far, self.lean = self.r.solve(self.site, self.at + self.astray, self.yaw[self.site], self.q, 2, 0.002)
        self.lost = max(self.lost, self.far)
        hold_ = np.zeros(self.n)
        if self.cups is not None:
            self.r.d.qpos[self.r.adr] = self.q
            mujoco.mj_kinematics(self.r.m, self.r.d)
            mujoco.mj_comPos(self.r.m, self.r.d)
            mujoco.mj_jacSite(self.r.m, self.r.d, self.r.jp, self.r.jr, self.r.m.site("vac").id)
            hold_ = self.r.jp[2, self.r.dof] * run.lid_mass() * 9.81
        self.servo(hold_)
        for _ in range(run.ROUNDS):
            mujoco.mj_step1(m, d)
            self.forces()
            mujoco.mj_step2(m, d)
            self.after()
        self.peak = np.maximum(self.peak, np.abs(d.qfrc_actuator[self.r.there[1]]) / self.limit)
        self.load = self.load + (d.qfrc_actuator[self.r.there[1]] / self.limit - self.load) * run.ROUNDS * run.DT / STEADY
        self.most = np.maximum(self.most, np.abs(self.load))
        self.look()
        if self.film is not None and d.time >= self.next_frame:
            self.frames.append((d.time, d.qpos.copy(), dict(self.held)))
            self.next_frame += self.film


def _servo(self, hold_):
    kp, kv = self.m.actuator_gainprm[self.act, 0], -self.m.actuator_biasprm[self.act, 2]
    ahead = (self.q - self.before) / (run.ROUNDS * run.DT) * kv / kp
    self.before = self.q.copy()
    self.slow = np.clip(self.slow + 4.0 * (self.q - self.d.qpos[self.r.there[0]]) * run.ROUNDS * run.DT, -0.02, 0.02)
    self.d.ctrl[self.act] = self.q + self.slow + ahead + hold_ / kp


Hands.step, Hands.servo = _step, _servo


# ---------------------------------------------------------------- the runs

ACTS = {"find the base": lambda t: t.touch_off(), "board in": lambda t: t.board_in(),
        "plug J1": lambda t: t.plug_in("J1"), "plug J2": lambda t: t.plug_in("J2"), "lid on": lambda t: t.lid_on(),
        "lid screws in": lambda t: t.screws_in(run.LID_SCREWS, ORDER, "lid screws in"),
        "lid screws out": lambda t: t.screws_out(run.LID_SCREWS, ORDER[::-1], "lid screws out"),
        "lid off": lambda t: t.lid_off(), "unplug J1": lambda t: t.unplug("J1", True), "unplug J2": lambda t: t.unplug("J2", True),
        "board out": lambda t: t.board_out()}


def where_is(out):
    part = "" if len(WORK) == 3 else "-" + "+".join(WORK)        # a place from which it does only some of the steps
    with open(os.path.join(out, f"stand-{REV}-{ID}{part}.json")) as f:
        return json.load(f)


def one(job):
    out, mm, err, seed, fault, film = job
    shift, turn = build.draw(mm, seed)
    t = None
    try:
        t = Hands(where_is(out), "touch", shift, turn, seed, err, 0.0, fault, film)
        row = t.unit()
    except Exception as e:
        import traceback
        row = {"rev": REV, "arm": ID, "robot": ID, "sense": "touch", "fault": fault, "err_mm": err, "broke": f"{type(e).__name__}: {e}", "at": traceback.format_exc()[-600:]}
    row.update({"mm": mm, "seed": seed})
    return (row, t) if film else row


def some(out, err, seed, steps):
    """Only these steps, with the box where the plan has it, for a robot that cannot do them all from one place."""
    row = {"rev": REV, "robot": ID, "tools": list(WORK), "err_mm": err, "seed": seed, "steps": [], "off_plan_mm": None}
    try:
        t = Hands(where_is(out), "blind", (0, 0), 0.0, seed, err)
        t.yaw_drv, t.stuck = 0.0, ""
        for x in steps:
            row["went_on"] = bool(ACTS[x](t))
            if not row["went_on"]:
                break
        row.update({"steps": t.steps, "deepest_mm": round(t.deep / MM, 3), "off_plan_mm": round(t.lost / MM, 3)})
    except Exception as e:
        row["broke"] = f"{type(e).__name__}: {e}"
    with open(os.path.join(out, f"some-{REV}-{ID}.jsonl"), "a") as f:
        f.write(json.dumps(row) + "\n")
    print({k: v for k, v in row.items() if k != "steps"}, [(x["step"], x["did"], x["why"], x.get("corners_mm"), x.get("steady_share"), x.get("near_mm")) for x in row["steps"]])


def many(out, mms, errs, n, jobs):
    todo = [(out, mm, e, k, None, None) for mm in mms for e in errs for k in range(n)]
    rows, t = [], time.time()
    path = os.path.join(out, f"run-{REV}-{ID}.json")
    with Pool(jobs) as pool, open(path + "l", "a") as f:
        for row in pool.imap_unordered(one, todo, chunksize=1):
            rows.append(row)
            f.write(json.dumps(row) + "\n")
            f.flush()
            print(build.short(row), flush=True)
    rows.sort(key=lambda r: (r["mm"], r["err_mm"], r["seed"]))
    write(path, {"about": "Raw end states from cell/hands.py. Nothing here is judged.", "robot": ID, "mujoco": mujoco.__version__, "time_step_s": run.DT, "rows": rows})
    print(len(rows), "runs", round(time.time() - t, 1), "s", flush=True)


def needs(out, keep):
    """The job done with no error at all. Every place that a hand goes to is written down, with what it feels."""
    os.makedirs(keep, exist_ok=True)
    t = Hands(where_is(out), "blind", (0, 0), 0.0, 0)
    t.snaps = keep
    t.yaw_drv, t.stuck = t.yaw["drv"], ""
    t.keep("find the base")
    began = time.time()
    t.build()
    t.takedown()
    row = t.report(began)
    f = Hands(where_is(out), "touch", (0, 0), 0.0, 0)
    f.snaps, f.yaw_drv, f.stuck = keep, 0.0, ""
    f.touch_off()
    row["build"].insert(0, f.steps[0])
    write(os.path.join(out, f"needs-raw-{REV}-{ID}.json"), {"about": "Raw: the job with no error, and what each step asked of the hand. Places are in mm from the box's outer corner as it stands, x along its long side, z up from the bench.", "time_step_s": run.DT, **row})
    print(build.short({**row, "mm": 0, "seed": 0}))


def again(job):
    keep, step, what, size, seed = job
    with open(os.path.join(keep, f"{REV}-{step.replace(' ', '-')}.pkl"), "rb") as f:
        t = pickle.load(f)
    t.d.tree_asleep[:] = -(1 + mujoco.mjMINAWAKE)       # a copy forgets which bodies sleep together
    mujoco.mj_forward(t.m, t.d)
    for h in (*t.hand.values(), t.__dict__):
        h.setdefault("load", np.zeros(t.n)), h.setdefault("most", np.zeros(t.n))
        for k in ("tilt", "tilt_from", "tilt_goal"):
            h.setdefault(k, np.zeros(3))
    t.steps, t.deep, t.log = [], 0.0, []
    t.draws, t.rng = np.random.default_rng([seed, 78]), np.random.default_rng([seed, 79])
    t.sense = "touch"
    if what == "mm":
        t.err = size * MM
    elif what == "lean":
        t.askew = math.radians(size)
    elif what == "soft":
        for s in SIDES:
            for i, l in enumerate(ROBOT["hands"][s]["links"]):
                if l["type"] == "slide":
                    a = t.m.actuator(f"{s}a{i}").id
                    t.m.actuator_gainprm[a, 0], t.m.actuator_biasprm[a, 1] = size, -size
                    t.m.actuator_biasprm[a, 2] = -2 * math.sqrt(size * 4.0)
    row = {"rev": REV, "robot": ID, "step": step, "what": what, "size": size, "seed": seed}
    began = time.time()
    try:
        if "screws" in step:                            # three of the eight: two corners and one between
            some = [ORDER[0], ORDER[1], ORDER[-1]]
            row["went_on"] = bool(t.screws_in(run.LID_SCREWS, some, step) if step.endswith("in") else t.screws_out(run.LID_SCREWS, some, step))
        else:
            row["went_on"] = bool(ACTS[step](t))
        row.update({"note": t.steps[-1] if t.steps else {"step": step, "did": "failed", "why": "the probe meets nothing"}, "deepest_mm": round(t.deep / MM, 3), "wall_s": round(time.time() - began, 1)})
    except Exception as e:
        row["broke"] = f"{type(e).__name__}: {e}"
    return row


def sweep(out, keep, what, n, jobs, steps):
    sizes = [float(z) for z in os.environ["CELL_SIZES"].split(",")] if os.environ.get("CELL_SIZES") else [z for z in figure("error", {"mm": "steps", "lean": "lean", "soft": "soft"}[what]) if z]
    steps = [x for x in (steps or list(ACTS)) if os.path.exists(os.path.join(keep, f"{REV}-{x.replace(' ', '-')}.pkl"))]
    rows, t, lost = [], time.time(), {x: 0 for x in steps}
    path = os.path.join(out, f"sweep-{what}-{REV}-{ID}.json")
    with Pool(jobs, maxtasksperchild=20) as pool, open(path + "l", "a") as f:
        for z in sizes:                             # from small to large; a step that has failed every time at two sizes is left there
            on = [x for x in steps if lost[x] < 2]
            # a run of the two steps with screws goes to three screws already
            todo = sorted(((keep, x, what, z, k) for x in on for k in range(max(1, n // 2) if "screws" in x else n)), key=lambda j: "screws" not in j[1])
            got = []
            for row in pool.imap_unordered(again, todo, chunksize=1):
                got.append(row)
                f.write(json.dumps(row) + "\n")
                f.flush()
            rows += got
            for x in on:
                lost[x] = 0 if any(r.get("went_on") for r in got if r["step"] == x) else lost[x] + 1
            print(what, z, {x: f"{sum(bool(r.get('went_on')) for r in got if r['step'] == x)}/{sum(r['step'] == x for r in got)}" for x in on}, round(time.time() - t), "s", flush=True)
    rows = {(r["step"], r["size"], r["seed"]): r for r in map(json.loads, open(path + "l"))}     # with what earlier sweeps wrote
    rows = sorted(rows.values(), key=lambda r: (list(ACTS).index(r["step"]), r["size"], r["seed"]))
    write(path, {"about": f"Raw: each step by itself, from a perfect start, with an error of the hand ({what}). Nothing here is judged.", "time_step_s": run.DT, "rows": rows})
    print(len(rows), "steps", round(time.time() - t, 1), "s")


def film(out, mm, err, seed, keep):
    row, t = one((out, mm, err, seed, None, 1 / 15))
    os.makedirs(keep, exist_ok=True)
    write(os.path.join(keep, "row.json"), row)
    if t is None:
        sys.exit(row["broke"])
    mujoco.mj_saveModel(t.m, os.path.join(keep, "model.mjb"), None)
    with open(os.path.join(keep, "frames.pkl"), "wb") as f:
        pickle.dump(t.frames, f)
    print(build.short(row), len(t.frames), "states")


LOOKS = {"front": ([0.45, -0.08, 0.20], 1.7, 246, -20), "over": ([0.45, 0.0, 0.05], 1.05, 262, -48)}      # what it looks at, how far, turn, height


def draw(keep, to, every=None, look="front", size=(1280, 960)):
    """Nothing is posed: each picture is a state that the run reached. The tool that a hand does not hold is not drawn."""
    os.makedirs(to, exist_ok=True)
    import show
    m = mujoco.MjModel.from_binary_path(os.path.join(keep, "model.mjb"))
    d = mujoco.MjData(m)
    row, frames = json.load(open(os.path.join(keep, "row.json"))), pickle.load(open(os.path.join(keep, "frames.pkl"), "rb"))
    m.vis.global_.offwidth, m.vis.global_.offheight = size
    c = mujoco.MjvCamera()
    c.lookat[:], c.distance, c.azimuth, c.elevation = LOOKS[look]
    steps = [x for phase in ("build", "teardown") for x in row[phase] if x.get("hand")]
    if every:
        times = [(f"{k:05d}", k * every) for k in range(int(frames[-1][0] / every))]
    else:                                             # two thirds of the way through each step
        times = [(f"{k:02d}-{x['step'].replace(' ', '-').replace(',', '')}", x["from_s"] + 0.66 * x["seconds"]) for k, x in enumerate(steps)]
    tools = {"vac": ["vac"], "cup2": ["cup2"], "drv": ["drv"], "grip": ["drv"]}
    shown = m.geom_rgba[:, 3].copy()
    with mujoco.Renderer(m, size[1], size[0]) as r:
        r.scene.flags[mujoco.mjtRndFlag.mjRND_SHADOW] = 1
        for name, t in times:
            near = min(range(len(frames)), key=lambda k: abs(frames[k][0] - t))
            q = frames[near][1]                          # some frames, as a screw turns, name only the working hand's tool
            held = next(frames[k][2] for k in range(near, -1, -1) if isinstance(frames[k][2], dict))
            d.qpos[:] = q
            mujoco.mj_forward(m, d)
            on = {b for tool in held.values() for b in tools[tool]} | ({"nose"} if set(held.values()) & {"drv", "grip"} else set())
            for g in range(m.ngeom):
                b = m.body(m.geom_bodyid[g]).name
                if b in ("vac", "cup2", "drv", "nose"):
                    finger = m.geom(g).name.startswith("finger")
                    good = b in on and (b != "nose" or finger == ("grip" in held.values()))
                    m.geom_rgba[g, 3], m.geom_group[g] = (1.0 if good and m.geom(g).name != "probe" else 0.0), 0
            r.update_scene(d, c)
            px = r.render().copy()
            px[(px == 0).all(axis=2)] = 255                  # the empty sky is white paper
            show.png(os.path.join(to, name + ".png"), px)
    print(len(times), "pictures in", to)


if __name__ == "__main__":
    what, a = sys.argv[3], sys.argv[4:]
    if what == "stand":
        stand(a[0], float(a[1]) if len(a) > 1 else 50, int(a[2]) if len(a) > 2 else 6)
    elif what == "run":
        many(a[0], [float(x) for x in a[1].split(",")], [float(x) for x in a[2].split(",")], int(a[3]), int(a[4]) if len(a) > 4 else 4)
    elif what == "needs":
        needs(a[0], a[1])
    elif what == "some":
        some(a[0], float(a[1]), int(a[2]), a[3:])
    elif what == "film":
        film(a[0], float(a[1]), float(a[2]), int(a[3]), a[4])
    elif what == "draw":
        draw(a[0], a[1], float(a[2]) if len(a) > 2 and a[2] != "0" else None, a[3] if len(a) > 3 else "front")
    elif what == "sweep":
        sweep(a[0], a[1], a[2], int(a[3]), int(a[4]) if len(a) > 4 else 6, a[5:])
