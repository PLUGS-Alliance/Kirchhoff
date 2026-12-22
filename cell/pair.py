"""The steps of revision A that need two hands at once, tried by any robot that is a file.

Revision B was drawn so that one hand is enough. Revision A has two places where one hand holds while the other works, and
cell/build.py leaves them out. Each is a small scene of its own here. The right hand holds and the left works, because
both places are at the box's right end: the other way round, a robot has to cross its arms.
  lead   the right hand holds a mains lead in the board's terminal J2; the left turns the terminal's screw; the right pulls
         to test it; then the screw is loosened and the lead comes out
  ring   the right hand holds the lid on its right edge beside the box; the left puts the bond wire's ring on the lid's stud
  nut    the same, and the left brings the nut with its washer and turns it home
  unnut  the same, and the left finds the nut and turns it off
The hands, the robot's own error and the way it is drawn are those of cell/hands.py. Figures are in worlds/any.json, "pair".
It writes what happened and judges nothing: the Rattle crate cell/ does that.
Declared, and not shown: the lead and the ring are held as tools, so nothing here shows them being picked up; the wire
behind them is not modelled; between the ring and the nut the ring stays on its stud by itself.

  pair.py perfect places OUT                                      where each hand goes, for the job's own file
  pair.py ROBOT stand TASK OUT [SECONDS]
  pair.py ROBOT run TASK[,TASK] OUT WHAT SIZE[,SIZE] N [JOBS]     WHAT is mm or lean
"""
import json, math, os, sys, time

WORDS = sys.argv[:]
os.environ["CELL_TWO"] = "1"
sys.argv = ["hands.py", WORDS[1], "A"]
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hands as H
import numpy as np
import mujoco
import robot as robots
import run
from run import MM, NEST, nums, SEEN

PAIR = H.ANY["pair"]
DT, ROUNDS = 0.0005, 4
HOLDS, WORKS = "right", "left"
SITE = {"right": "drv", "left": "vac"}                       # cell/hands.py's names for what is in each hand


def fact(name):
    row = PAIR[name]
    return row["value"] if "value" in row else row["values"]


def box(p):
    """A place given in the drawing's mm, from the box's outer corner, in the scene's metres."""
    return NEST + np.array(p, float) * MM


# ---------------------------------------------------------------- shapes

def hole(name, sides, inner, depth, chamfer, wall, more):
    """A straight hole with a chamfered mouth, made of flat boxes. Its axis is z, its mouth at z = 0, and it goes down."""
    out, c = [], chamfer
    for k in range(sides):
        a = 2 * math.pi * k / sides
        ca, sa = math.cos(a), math.sin(a)
        half = math.tan(math.pi / sides) * (inner + wall)
        q = f"{math.cos(a / 2)} 0 0 {math.sin(a / 2)}"
        r = inner + wall / 2
        out.append(f'<geom name="{name}{k}" type="box" pos="{r * ca} {r * sa} {-(c + depth) / 2}" quat="{q}" size="{wall / 2} {half} {(depth - c) / 2}" {more}/>')
        if c:
            # its face goes from the bore's edge out to the mouth's edge
            t = wall / 2
            m = np.array([inner + c / 2 + t * math.sqrt(0.5), -c / 2 - t * math.sqrt(0.5)])
            tilt = robots.quat(H.turns([0, 0, 1], np.array([a]))[0] @ H.turns([0, 1, 0], np.array([math.pi / 4]))[0])
            out.append(f'<geom name="{name}m{k}" type="box" pos="{m[0] * ca} {m[0] * sa} {m[1]}" quat="{nums(tilt)}" size="{c * math.sqrt(0.5)} {half} {t}" {more}/>')
    return "".join(out)


def peg(name, r, long, chamfer):
    """A round peg with a coned end, as a mesh: its end at z = 0, and it goes down. The cone is on the peg because a flat
    end on a sharp bore's edge catches there in the engine, however small the miss: the push goes along the axis."""
    ring = lambda q, z: [(q * math.cos(2 * math.pi * k / 32), q * math.sin(2 * math.pi * k / 32), z) for k in range(32)]
    pts = ring(r - chamfer, 0.0) + ring(r, -chamfer) + ring(r, -long)
    return f'<mesh name="{name}" vertex="{" ".join(nums(p) for p in pts)}"/>'


SOLID = 'contype="1" conaffinity="1"'
TOWARDS = {"x": "0.7071068 0 0.7071068 0", "-x": "0.7071068 0 -0.7071068 0", "z": "1 0 0 0"}      # where a hole's mouth faces


def nose(inside, soft=None):
    """The end of the right hand's tool, on the driver's own springs."""
    f = run.fact
    return (f'<body name="nose" pos="%s" gravcomp="1"><inertial pos="0 0 0" mass="0.06" diaginertia="1e-5 1e-5 1e-5"/>'
            f'<joint name="nx" type="slide" axis="1 0 0" stiffness="{f("driver", "nose_stiff")[0]}" damping="12"/>'
            f'<joint name="ny" type="slide" axis="0 1 0" stiffness="{f("driver", "nose_stiff")[0]}" damping="12"/>'
            f'<joint name="nz" type="slide" axis="0 0 1" stiffness="{f("driver", "nose_stiff")[1]}" damping="12"/>'
            f'<joint name="nrx" axis="1 0 0" stiffness="{f("driver", "nose_turn")}" damping="0.006"/>'
            f'<joint name="nry" axis="0 1 0" stiffness="{f("driver", "nose_turn")}" damping="0.006"/>{inside}<site name="nose" size="0.001"/></body>')


class Task:
    """What a task puts in each hand, what stands in the scene, and where the hands go."""

    def __init__(self, name):
        self.name = name
        crank = fact("crank") * MM
        self.lid = name != "lead"
        if name == "lead":
            t = fact("terminal")
            self.pole = np.array([t[0], t[1], t[2]])                      # the opening's middle, on the terminal's face
            self.screw = np.array([t[3], t[1], t[4]])                     # the screw's hole, at the housing's top
            self.ferrule, self.grip = fact("ferrule")[1], fact("ferrule")[2]
            self.full = self.pole + [self.grip - fact("strip"), 0, 0]     # the fingers' place when the lead is home
            self.back = self.full + [fact("strip") + 2.0, 0, 0]
            H.TIP[SITE[HOLDS]] = [-crank, 0, 0.12]
            H.TIP[SITE[WORKS]] = [0, 0, run.NOSE]
        else:
            s = fact("lid_stud")
            self.stud = np.array([s[0] - s[3], s[1], s[2]])               # the stud's free end
            self.edge = np.array(fact("lid_hold"))                        # where the left hand holds the lid
            self.start = self.stud - [fact("ring")[2] + 6.0, 0, 0]
            deep = {"ring": s[3] - 4.0, "nut": s[3] - 4.0 - 1.5, "unnut": 3.0}[name]
            self.home = self.stud + [deep, 0, 0]
            H.TIP[SITE[HOLDS]] = [0, 0, 0.10]
            H.TIP[SITE[WORKS]] = [crank, 0, 0.13]

    def heads(self, yaw, turn=None):
        lx, _, lz = H.TIP[SITE[HOLDS]]
        rx, _, rz = H.TIP[SITE[WORKS]]
        spin = lambda a: f'euler="0 0 {math.degrees(a or 0.0):.8g}"'
        look = f'{SEEN} material="tool" mass="0"'
        if self.name == "lead":
            r, long, grip = [a * MM for a in fact("ferrule")]
            up = lz - 0.042
            ins = fact("insulation") * MM
            thin = fact("finger") * MM
            holds = (f'<geom type="capsule" fromto="0 0 0 0 0 {up}" size="0.006" {look}/>'
                    f'<geom name="bar" type="capsule" fromto="0 0 {up} {lx} 0 {up}" size="0.0025" {SOLID} material="tool" mass="0"/>'
                    f'<geom type="capsule" fromto="{lx} 0 {up} {lx} 0 {lz - 0.008}" size="0.0025" {look}/>'
                    + "".join(f'<geom name="finger{k}" type="box" pos="{lx} {k * (ins + thin / 2)} {lz - 0.004}" size="0.004 {thin / 2} 0.007" {SOLID} material="tool" mass="0"/>' for k in (-1, 1))
                    + f'<body name="lead" pos="{lx} 0 {lz}" gravcomp="1"><inertial pos="0 0 0" mass="0.004" diaginertia="2e-7 2e-7 2e-7"/>'
                      f'<joint name="ly" axis="0 1 0" stiffness="{fact("lead_turn")}" armature="1e-4" damping="0.008"/><joint name="lz" axis="0 0 1" stiffness="{fact("lead_turn")}" armature="1e-4" damping="0.008"/>'
                      f'<geom name="jacket" type="cylinder" fromto="0.01 0 0 {-(grip - long)} 0 0" size="{ins}" {SEEN} mass="0" rgba="0.15 0.15 0.15 1"/>'
                      f'<geom name="ferrule" type="capsule" fromto="{-(grip - long)} 0 0 {-(grip - r)} 0 0" size="{r}" contype="3" conaffinity="3" friction="{fact("grip")} 0.005 0.0001" mass="0" rgba="0.8 0.6 0.3 1"/>'
                      f'<site name="end" pos="{-grip} 0 0" size="0.0005"/></body>')
            bit = fact("terminal_screw")
            inside = f'<geom name="blade" type="mesh" mesh="blade" {SOLID} material="tool" mass="0"/>'
            works = (f'<geom name="drv_can" type="cylinder" fromto="0 0 0 0 0 {rz - 0.04}" size="0.022" {SOLID} material="tool" mass="0"/>'
                     + nose(inside) % f"0 0 {rz}")
        else:
            e = self.edge
            at = lambda p: run.DOWN @ (np.array(p, float) - e) * MM + [lx, 0, lz]
            mid, end = at([e[0], 86.0, e[2] - 151.0]), at(self.stud)
            holds = (f'<geom type="capsule" fromto="0 0 0 0 0 {lz - 0.01}" size="0.008" {look}/>'
                    f'<body name="lid" pos="0 0 0" gravcomp="1"><inertial pos="{nums(mid)}" mass="{fact("lid_mass")}" diaginertia="0.006 0.005 0.0017"/>'
                    f'<geom name="plate" type="box" pos="{nums(mid)}" size="0.0015 0.086 0.151" {SOLID} mass="0" rgba="0.7 0.72 0.75 0.6"/>'
                    f'<geom name="stud" type="mesh" mesh="stud" pos="{nums(end)}" quat="{TOWARDS["-x"]}" {SOLID} mass="0" rgba="0.6 0.6 0.6 1"/>'
                    f'<site name="end" pos="{nums(end)}" size="0.0005"/></body>')
            inner, wall, thick, _ = {"ring": fact("ring"), "nut": fact("nut"), "unnut": fact("socket")}[self.name]
            # the mouth faces the stud: along the tool's own +x
            inside = f'<body name="part" quat="{TOWARDS["x"]}" gravcomp="1"><inertial pos="0 0 0" mass="0.002" diaginertia="1e-7 1e-7 1e-7"/>{hole("part", 8, inner * MM, thick * MM, 0.0, wall * MM, SOLID + " mass=" + chr(34) + "0" + chr(34))}<site name="mouth" size="0.0005"/></body>'
            works = (f'<geom type="capsule" fromto="0 0 0 0 0 {rz}" size="0.010" {look}/>'
                     f'<geom name="angle_head" type="capsule" fromto="0 0 {rz} {rx - 0.012} 0 {rz}" size="0.007" {look}/>' + nose(inside) % f"{rx} 0 {rz}")
        own = {HOLDS: (holds, lx, lz), WORKS: (works, rx, rz)}
        body = lambda side, turned: (f'<body name="{SITE[side]}" {spin(turned)} gravcomp="1"><inertial pos="0 0 0.05" mass="{fact("tool_mass")}" diaginertia="0.001 0.001 0.001"/>{own[side][0]}'
                                     f'<site name="{SITE[side]}" pos="{own[side][1]} 0 {own[side][2]}" size="0.001"/></body>')
        return body("left", yaw), body("right", turn)

    def pegs(self):
        """The peg of the task, as an asset."""
        if self.name == "lead":
            bit = fact("terminal_screw")
            return peg("blade", bit[1] * MM, 0.03, bit[3] * MM)
        r, mouth = {"ring": (2.0, fact("ring")[3]), "nut": (2.0, fact("nut")[3]), "unnut": (3.5, fact("socket")[3])}[self.name]
        return peg("stud", r * MM, fact("lid_stud")[3] * MM, mouth * MM)

    def world(self):
        out = ['<geom name="bench" type="plane" size="2 2 0.1" pos="0 0 0" contype="1" conaffinity="1" rgba="0.9 0.9 0.88 1"/>']
        slab = lambda name, a, b, c: f'<geom name="{name}" type="box" pos="{nums(box([sum(a) / 2, sum(b) / 2, sum(c) / 2]))}" size="{nums([(q[1] - q[0]) / 2 * MM for q in (a, b, c)])}" {SOLID} rgba="0.62 0.65 0.7 1"/>'
        out += [slab("floor", (0, 302), (0, 172), (0, 3)), slab("wall_right", (285, 302), (0, 172), (3, 48)), slab("wall_front", (0, 302), (0, 17), (3, 48)), slab("wall_back", (0, 302), (155, 172), (3, 48)), slab("wall_left", (0, 17), (0, 172), (3, 48)),
                slab("board", (23, 258), (21, 151), (6, 7))]
        if self.name != "lead":
            return "".join(out)
        half, chamfer = fact("opening")
        bit = fact("terminal_screw")
        for k, y in enumerate((self.pole[1], self.pole[1] + 7.62)):
            face, top = box([self.pole[0], y, self.pole[2]]), box([self.screw[0], y, self.screw[2]])
            out.append(f'<body name="cage{k}" pos="{nums(face)}" quat="{TOWARDS["x"]}">{hole(f"cage{k}_", 4, half * MM, 0.0088, chamfer * MM, 0.001, SOLID)}</body>')
            out.append(f'<body name="well{k}" pos="{nums(top)}">{hole(f"well{k}_", 8, bit[0] * MM, bit[2] * MM, 0.0, 0.0012, SOLID)}'
                       f'<geom name="slot{k}" type="cylinder" fromto="0 0 {-(bit[2] + 1) * MM} 0 0 {-bit[2] * MM}" size="{(bit[0] + 0.5) * MM}" {SOLID} rgba="0.8 0.8 0.5 1"/></body>')
        # the clamp's plate, under the lead of the first pole
        out.append(f'<body name="clamp" pos="{nums(box([self.pole[0] - 4.8, self.pole[1], self.pole[2] - half - 0.4]))}" gravcomp="1"><inertial pos="0 0 0" mass="0.01" diaginertia="1e-7 1e-7 1e-7"/>'
                   f'<joint name="clamp" type="slide" axis="0 0 1" range="0 {2 * half * MM}" armature="0.5" damping="400"/><geom name="clamp" type="box" size="0.0035 {(half - 0.1) * MM} 0.0004" contype="2" conaffinity="2" friction="{fact("grip")} 0.005 0.0001"/></body>')
        return "".join(out)

    def goals(self, side):
        """Every place that a hand goes to, for the search of a stance."""
        if self.name == "lead":
            more = [np.array([0, 7.62, 0]) * k for k in (0, 1)]
            if side == HOLDS:
                return [(SITE[HOLDS], box(p + m)) for m in more for p in (self.back + [0, 0, 60], self.back, self.full)] + [(SITE[HOLDS], box(self.back + [0, 0, 110]))]
            return [(SITE[WORKS], box(self.screw + m + [0, 0, z])) for m in more for z in (40, -2)] + [(SITE[WORKS], box(self.screw + [0, 0, 100]))]
        if side == HOLDS:
            return [(SITE[HOLDS], box(self.edge + [0, 0, z])) for z in (60, 0)] + [(SITE[HOLDS], box(self.edge + [0, 0, 60]))]
        return [(SITE[WORKS], box(p)) for p in (self.start, self.home)] + [(SITE[WORKS], box(self.start + [0, 0, 60]))]


# ---------------------------------------------------------------- the two hands

def where_is(out, task):
    if H.ROBOT["kind"] == "no robot":
        return {"robot": H.ID, "foot": [0, 0, 0], "turn": [1, 0, 0, 0], "hands": {s: {"flange": H.ROBOT["hands"][s]["wrist"], "tools": {}, "start": None} for s in H.SIDES}}
    # the ring, the nut on and the nut off are done from one place
    with open(os.path.join(out, f"stand-pair-{'lead' if task == 'lead' else 'ring'}-{H.ID}.json")) as f:
        return json.load(f)


class Two:
    def __init__(self, task, where, err, lean, seed, film=None):
        self.task, self.where, self.err, self.askew = task, where, err * MM, math.radians(lean)
        run.heads, H.ASSETS = task.heads, task.pegs()
        H.build.tools = lambda: ("", "")                       # no board cups here
        b, a = H.body_xml(where)
        self.m = m = mujoco.MjModel.from_xml_string(
            f'<mujoco><compiler angle="degree" autolimits="true"/><option timestep="{DT}" integrator="implicitfast" cone="elliptic" impratio="5"/>'
            f'<visual><global offwidth="1600" offheight="1200"/></visual><default><geom solref="{4 * DT} 1" solimp="0.98 0.999 0.0002" friction="0.3 0.005 0.0001"/></default>'
            f'<asset><material name="arm" rgba="0.8 0.8 0.82 1"/><material name="tool" rgba="0.25 0.3 0.35 1"/><material name="rubber" rgba="0.1 0.1 0.1 1"/>{task.pegs()}</asset>'
            f'<worldbody><light pos="0.3 -0.6 1.6" dir="0 0.4 -1"/>{task.world()}{b}</worldbody><actuator>{a}</actuator>'
            f'<sensor><force site="flange"/><torque site="flange"/><force site="flange_left"/><torque site="flange_left"/></sensor></mujoco>')
        self.d = mujoco.MjData(m)
        self.robot = H.light(where)
        self.draws = np.random.default_rng([seed, 91])
        self.h, self.film, self.frames, self.next_frame = {}, film, [], 0.0
        self.felt = {s: np.zeros(4) for s in H.SIDES}
        self.push, self.gap, self.lost, self.count, self.near = 0.0, 9e3, 0.0, 0, {}
        for s in H.SIDES:
            r = H.reach(self.robot, s, where["hands"][s].get("start"))
            site, p = task.goals(s)[-1]
            r.rest = np.array(where["hands"][s]["start"]) if where["hands"][s].get("start") else r.rest
            q, far, lean_ = r.solve(site, p, 0.0, r.rest, 300, 0.002)
            if far > 2e-4 or lean_ > 2e-3:
                raise RuntimeError(f"the {s} hand does not get to where it starts: {far / MM:.1f} mm, {math.degrees(lean_):.2f} degrees")
            q_at, dofs = [m.joint(j).qposadr[0] for j in r.joints], [m.joint(j).dofadr[0] for j in r.joints]
            act = [m.actuator(f"{s}a{i}").id for i in range(r.n)]
            self.h[s] = {"r": r, "q": q, "before": q.copy(), "slow": np.zeros(r.n), "at": p.copy(), "site": site, "adr": q_at, "dof": dofs, "act": act, "off": np.zeros(3), "from": np.zeros(3), "to": np.zeros(3),
                         "limit": m.jnt_actfrcrange[[m.joint(j).id for j in r.joints], 1], "peak": np.zeros(r.n), "load": np.zeros(r.n), "most": np.zeros(r.n)}
            self.d.qpos[q_at], self.d.ctrl[act] = q, q
        self.drv, self.lead = m.body(SITE[WORKS]).id, m.body("lid" if task.lid else "lead").id
        k = 0 if HOLDS == "right" else 6
        self.scale = slice(k, k + 3)                            # the push on the wrist of the hand that holds
        self.twist, self.on_lid, self.clamp = np.zeros(3), np.zeros(3), 0.0
        mujoco.mj_forward(m, self.d)

    def tick(self):
        m, d = self.m, self.d
        for s, h in self.h.items():
            h["q"], far, _ = h["r"].solve(h["site"], h["at"] + h["off"], 0.0, h["q"], 2, 0.002)
            self.lost = max(self.lost, far)
            kp, kv = m.actuator_gainprm[h["act"], 0], -m.actuator_biasprm[h["act"], 2]
            ahead = (h["q"] - h["before"]) / (ROUNDS * DT) * kv / kp
            h["before"] = h["q"].copy()
            h["slow"] = np.clip(h["slow"] + 4.0 * (h["q"] - d.qpos[h["adr"]]) * ROUNDS * DT, -0.02, 0.02)
            d.ctrl[h["act"]] = h["q"] + h["slow"] + ahead
        d.xfrc_applied[self.drv, 3:] = self.twist
        if self.task.lid:
            d.xfrc_applied[self.lead, 3:] = self.on_lid
        else:
            d.qfrc_applied[m.joint("clamp").dofadr[0]] = self.clamp
        for _ in range(ROUNDS):
            mujoco.mj_step(m, d)
        if not np.isfinite(d.qacc).all() or d.warning[mujoco.mjtWarning.mjWARN_BADQACC].number:
            raise RuntimeError("the scene broke")
        for k, s in enumerate(("right", "left")):
            f, t = d.sensordata[6 * k:6 * k + 3], d.sensordata[6 * k + 3:6 * k + 6]
            self.felt[s] = np.maximum(self.felt[s], [abs(f[2]), math.hypot(f[0], f[1]), abs(t[2]), math.hypot(t[0], t[1])])
            h = self.h[s]
            share = d.qfrc_actuator[h["dof"]] / h["limit"]
            h["peak"], h["load"] = np.maximum(h["peak"], np.abs(share)), h["load"] + (share - h["load"]) * ROUNDS * DT / H.STEADY
            h["most"] = np.maximum(h["most"], np.abs(h["load"]))
        a, b = d.site("flange").xpos, d.site("flange_left").xpos
        self.gap = min(self.gap, float(np.linalg.norm(a - b)) / MM)
        self.count += 1
        if self.count % 50 == 0 and H.ROBOT.get("body"):
            self.look()
        if self.film and d.time >= self.next_frame:
            self.frames.append((d.time, d.qpos.copy()))
            self.next_frame += self.film

    def look(self):
        """How near the arms come to each other, to the bench and the chest, and the right arm to the lid that stands."""
        d, m = self.d, self.m
        p = {s: H.line(d, m, s, self.h[s]["r"].n) for s in H.SIDES}
        a, b = p["right"], p["left"]
        new = {"arms": float((np.linalg.norm(a[0][:, None] - b[0][None], axis=2) - a[1][:, None] - b[1][None]).min()),
               "bench or chest": min(H.room(self.where, d, m, s, self.h[s]["r"].n) for s in H.SIDES)}
        if self.task.lid:
            g = m.geom("plate").id
            w = p[WORKS]
            own = (w[0] - d.geom_xpos[g]) @ d.geom_xmat[g].reshape(3, 3)
            new["arm and lid"] = float((np.linalg.norm(np.maximum(np.abs(own) - m.geom_size[g], 0), axis=1) - w[1]).min())
        for k, v in new.items():
            self.near[k] = min(self.near.get(k, 9e3), round(v / MM, 1))

    def go(self, side, p, speed):
        """One hand goes straight there, starting and stopping gently. The other keeps still."""
        h = self.h[side]
        a, b = h["at"].copy(), np.array(p, float)
        way = b - a
        if np.hypot(way[0], way[1]) > H.figure("error", "fresh") or not h.get("been"):
            h["been"] = True
            g = self.draws.uniform(0, 2 * math.pi)
            h["from"], h["to"] = h["off"].copy(), self.err * np.array([math.cos(g), math.sin(g), self.draws.uniform(-1, 1)])
            if self.askew:
                g = self.draws.uniform(0, 2 * math.pi)
                h["r"].lean = H.turns([math.cos(g), math.sin(g), 0.0], np.array([self.askew]))[0]
        n = max(1, int(np.linalg.norm(way) / speed / (ROUNDS * DT)))
        soft = min(n // 2, int(0.08 / (ROUNDS * DT)))
        s, v = 0.0, 0.0
        for k in range(n + soft):
            v = min(1.0, (k + 1) / max(1, soft), (n + soft - k) / max(1, soft))
            s = min(1.0, s + v / n)
            h["at"], h["off"] = a + way * s, h["from"] + (h["to"] - h["from"]) * s
            self.tick()
        h["at"], h["off"], h["from"] = b, h["to"].copy(), h["to"].copy()

    def wait(self, t):
        for _ in range(int(t / (ROUNDS * DT))):
            self.tick()

    def ramp(self, t, act):
        n = int(t / (ROUNDS * DT))
        for k in range(n):
            act((k + 1) / n)
            self.tick()

    def spot(self, name):
        return self.d.site(name).xpos.copy()

    # -- the tasks
    def do(self):
        return self.do_lead() if self.task.name == "lead" else self.do_stud()

    def do_lead(self):
        t, out = self.task, {}
        self.go(HOLDS, box(t.back), 0.08)
        self.go(WORKS, box(t.screw + [0, 0, 40]), 0.08)
        still = self.felt[HOLDS].copy()
        self.felt[HOLDS][:] = 0
        self.go(HOLDS, box(t.full), 0.015)
        self.wait(0.2)
        out["push_n"] = round(float(self.felt[HOLDS][1]), 1)
        self.felt[HOLDS] = np.maximum(self.felt[HOLDS], still)
        deep = lambda: (box(t.pole)[0] - self.spot("end")[0]) / MM
        aside = lambda: float(np.abs((self.spot("end") - box(t.pole))[1:]).max()) / MM
        out["lead_in_mm"], out["lead_aside_mm"] = round(deep(), 2), round(aside(), 2)
        bit = fact("terminal_screw")
        # down until it stands on something; the spring gives up to a millimetre
        self.go(WORKS, box(t.screw + [0, 0, -bit[2] - 0.6]), 0.02)
        self.wait(0.2)
        out["bit_in_mm"] = round(float(box(t.screw)[2] - self.spot("nose")[2]) / MM, 2)
        turned = out["bit_in_mm"] > bit[2] - 0.4
        if turned:
            most = fact("terminal_torque")
            force = most / (0.2 * 0.003)

            def turn(u):
                self.twist[2], self.clamp = most * u, force * u
            self.ramp(0.6, turn)
            self.wait(0.1)
            out["torque_nm"] = most
            self.twist[2] = 0.0
            out["held_in_mm"] = round(deep(), 2)
            out["clamp_up_mm"] = round(float(self.d.joint("clamp").qpos[0]) / MM, 2)
            p, h = self.spot("end"), self.h[HOLDS]
            # the pull test: until the hand has pulled as hard as it should, or has moved 6 mm
            still, pulled = self.d.sensordata[self.scale].copy(), 0.0
            a = h["at"].copy()
            for k in range(int(1.2 / (ROUNDS * DT))):
                h["at"] = a + [min(0.006, 0.005 * k * ROUNDS * DT), 0, 0]
                self.tick()
                pulled = max(pulled, float(np.linalg.norm(self.d.sensordata[self.scale] - still)))
                if pulled >= fact("pull"):
                    break
            out["pull_n"], out["slip_mm"] = round(pulled, 1), round(float(self.spot("end")[0] - p[0]) / MM, 2)
            h["at"] = a
            self.wait(0.1)

            def loose(u):
                self.twist[2], self.clamp = -most * (1 - u), force * (1 - u) - 2.0 * u
            self.ramp(0.4, loose)
            self.twist[2] = 0.0
        self.go(WORKS, box(t.screw + [0, 0, 40]), 0.08)
        self.go(HOLDS, box(t.back), 0.03)
        # a soft hand comes short while the lead drags in its opening: it looks for up to 2 s whether the lead is out
        late = 0
        while -deep() < 1.0 and late * ROUNDS * DT < fact("out_wait"):
            self.tick()
            late += 1
        out["out_mm"], out["out_late_s"] = round(-deep(), 2), round(late * ROUNDS * DT, 2)
        return out

    def do_stud(self):
        t, out = self.task, {}
        self.go(HOLDS, box(t.edge), 0.08)
        self.go(WORKS, box(t.start), 0.08)
        self.wait(0.2)
        miss = self.spot("mouth") - self.spot("end")
        out["meets_mm"] = [round(float(a) / MM, 2) for a in miss]
        self.felt[WORKS][:] = 0
        self.go(WORKS, box(t.home), 0.015)
        self.wait(0.2)
        out["push_n"] = round(float(self.felt[WORKS][1]), 1)
        out["on_mm"] = round(float(self.spot("mouth")[0] - self.spot("end")[0]) / MM, 2)
        out["asked_mm"] = round(float(t.home[0] - t.stud[0]), 2)
        a, b = self.d.site("mouth").xmat.reshape(3, 3)[:, 2], self.d.body("lid").xmat.reshape(3, 3)[:, 0]
        out["askew_deg"] = round(math.degrees(math.acos(min(1.0, abs(float(a @ b))))), 2)
        if t.name != "ring" and out["on_mm"] > 0.8:
            most = fact("nut_torque")

            def turn(u):
                self.twist[0], self.on_lid[0] = -most * u, most * u
            before = self.spot("end")
            self.ramp(0.6, turn)
            self.wait(0.2)
            out["torque_nm"] = most
            out["lid_moved_mm"] = round(float(np.linalg.norm(self.spot("end") - before)) / MM, 3)
            self.twist[0] = self.on_lid[0] = 0.0
        return out


def one(job):
    out, name, what, size, seed, film = job
    row = {"robot": H.ID, "task": name, "what": what, "size": size, "seed": seed}
    began, t = time.time(), None
    try:
        task = Task(name)
        t = Two(task, where_is(out, name), size if what == "mm" else 0.0, size if what == "lean" else 0.0, seed, film)
        row.update(t.do())
        for s in H.SIDES:
            row[s] = {"felt": {k: round(float(v), 2) for k, v in zip(("along_n", "across_n", "twist_nm", "bend_nm"), t.felt[s])}, "torque_share": round(float(t.h[s]["peak"].max()), 3), "steady_share": round(float(t.h[s]["most"].max()), 3)}
        row["near_mm"] = t.near
        row["palms_mm"], row["plan_missed_mm"] = round(t.gap, 1), round(t.lost / MM, 3)
    except Exception as e:
        row["broke"] = f"{type(e).__name__}: {e}"
    row["wall_s"] = round(time.time() - began, 1)
    return (row, t) if film else row


def room_for_both(task, where):
    """The least room between the two arms, and between the working arm and the lid, with both hands at their work, m."""
    m, spots = H.light(where), {}
    for s in H.SIDES:
        r = H.reach(m, s, where["hands"][s]["start"])
        site, p = task.goals(s)[1]
        q, far, _ = r.solve(site, p, 0.0, r.rest, 200, 0.002)
        if far > 5e-4:
            return -1.0
        spots[s] = [np.array(a) for a in H.line(r.d, m, s, r.n)]
    a, b = spots["right"], spots["left"]
    least = float((np.linalg.norm(a[0][:, None] - b[0][None], axis=2) - a[1][:, None] - b[1][None]).min())
    if task.lid:
        w, mid, half = spots[WORKS], box([300.5, 86, 49.5 + 151]), np.array([0.0015, 0.086, 0.151])
        least = min(least, float((np.linalg.norm(np.maximum(np.abs(w[0] - mid) - half, 0), axis=1) - w[1]).min()))
    return least


def places(out):
    """Where each hand goes in each of these steps, for the job's own file. No robot is in it."""
    r = lambda p: [round(float(x), 2) for x in p]
    lead, ring, nut, unnut = (Task(x) for x in ("lead", "ring", "nut", "unnut"))
    clear = lambda t: {"holds": "the lid by its upper edge, stood on its right edge", "at_mm": [r(t.edge)]}
    flat = "level, pointing along +x at the stud"
    rows = [
        {"step": "lead", "hands_at_once": 2, "right": {"holds": "the lead behind its ferrule, level, pointing along -x into the terminal", "from_mm": r(lead.back), "to_mm": r(lead.full), "then": "pulls along +x to test it",
                                                       "pull_n": fact("pull")},
         "left": {"works": "a screwdriver, pointing straight down", "at_mm": [r(lead.screw)], "torque_nm": fact("terminal_torque")}},
        {"step": "ring", "hands_at_once": 2, "right": clear(ring), "left": {"works": f"the wire's ring in small pliers, {flat}", "from_mm": r(ring.start), "to_mm": r(ring.home)}},
        {"step": "nut", "hands_at_once": 2, "right": clear(nut), "left": {"works": f"a nut in an angled driver, {flat}", "from_mm": r(nut.start), "to_mm": r(nut.home), "torque_nm": fact("nut_torque")}},
        {"step": "unnut", "hands_at_once": 2, "right": clear(unnut), "left": {"works": f"a socket on an angled driver, {flat}", "from_mm": r(unnut.start), "to_mm": r(unnut.home), "torque_nm": fact("nut_torque")}},
    ]
    H.write(os.path.join(out, "pair-places.json"), {"about": "Raw: the steps of revision A that take two hands at once, and where each hand's tool goes.", "tasks": rows})


if __name__ == "__main__":
    if WORDS[2] == "places":
        places(WORDS[3])
        sys.exit()
    what, name, out = WORDS[2:5]
    if what == "stand":
        task = Task(name)
        run.heads, H.ASSETS = task.heads, task.pegs()
        H.build.tools = lambda: ("", "")
        H.goals, H.WORK, H.BOTH = task.goals, ("vac", "drv"), lambda where: room_for_both(task, where)
        H.stand(out, float(WORDS[5]) if len(WORDS) > 5 else 40, name=f"stand-pair-{name}-{H.ID}.json")
    else:
        kind, sizes, n = WORDS[5], [float(x) for x in WORDS[6].split(",")], int(WORDS[7])
        todo = [(out, t, kind, z, k, None) for t in name.split(",") for z in sizes for k in range(n)]
        path = os.path.join(out, f"pair-{H.ID}.jsonl")
        from multiprocessing import Pool
        with Pool(int(WORDS[8]) if len(WORDS) > 8 else 4) as pool, open(path, "a") as f:
            for row in pool.imap(one, todo, chunksize=1):
                f.write(json.dumps(row) + "\n")
                f.flush()
                print({k: v for k, v in row.items() if k not in ("left", "right", "robot")}, flush=True)
