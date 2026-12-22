"""A robot as a file, so that another can slot in. worlds/robots/README.md says what the file holds.

  robot.py take MODEL.xml ID OUT.json --stand BODY --right BODY [--left BODY] [--hold JOINT=RAD,...] [--about FILE.json]
        reads an open model (MuJoCo's XML or a URDF, without its meshes) and writes the robot's file: for each hand, the
        chain of joints from the body that stands still to the last link, with ranges, torques, masses and gains
  robot.py arm NAME OUT.json
        the same file for a one-handed arm that worlds/robots.json already holds
  robot.py perfect OUT.json [HANDS]
        a hand that goes where it is told: three slides and three turns, stiff and strong. It stands for "some control of
        positions in space", with no robot in particular behind it
  robot.py show FILE.json...
        what each file says, and how far its hands reach

It only copies what the model says. A limit that the model leaves out is written as null, and cell/hands.py refuses to
run a joint that has none. Figures that no model holds (repeatability, payload) come from --about, each with its mark.
"""
import hashlib, json, math, os, sys
from xml.etree import ElementTree
import numpy as np
import mujoco

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PLACE = os.path.join(ROOT, "worlds/robots")


def load(which):
    """A robot by its id, or by the path of its file."""
    path = which if which.endswith(".json") else os.path.join(PLACE, which + ".json")
    with open(path) as f:
        return json.load(f)


def quat(R):
    q = np.zeros(4)
    mujoco.mju_mat2Quat(q, np.asarray(R, float).flatten())
    return q


def mat(q):
    R = np.zeros(9)
    mujoco.mju_quat2Mat(R, np.asarray(q, float) / np.linalg.norm(q))
    return R.reshape(3, 3)


def bare(path, seen=()):
    """The model's tree without its shapes, meshes and pictures, its includes read in."""
    root = ElementTree.parse(path).getroot()
    if root.tag == "robot":                                  # a URDF
        for link in root.iter("link"):
            for x in [x for x in link if x.tag in ("visual", "collision")]:
                link.remove(x)
        return root
    for x in [x for x in root if x.tag == "include"]:
        for y in bare(os.path.join(os.path.dirname(path), x.get("file"))):
            root.append(y)
        root.remove(x)
    for x in [x for x in root if x.tag in ("asset", "keyframe", "visual", "sensor", "contact", "custom", "statistic", "equality", "tendon")]:
        root.remove(x)
    for a in list(root.iter("actuator")):
        for x in [x for x in a if x.get("tendon")]:
            a.remove(x)
    for c in root.iter("compiler"):
        c.attrib.pop("meshdir", None)
    for part in [x for x in root.iter() if x.tag in ("worldbody", "body", "frame", "replicate")]:
        for x in [x for x in part if x.tag in ("geom", "camera", "light")]:
            part.remove(x)
    return root


def lump(m, d, bodies, at, R):
    """Several bodies as one, in the frame (at, R): mass, mass centre, principal inertia and its axes."""
    mass = sum(m.body_mass[b] for b in bodies)
    if mass < 1e-9:
        return 1e-4, np.zeros(3), np.full(3, 1e-7), np.array([1.0, 0, 0, 0])
    com = sum(m.body_mass[b] * d.xipos[b] for b in bodies) / mass
    I = np.zeros((3, 3))
    for b in bodies:
        A, r = d.ximat[b].reshape(3, 3), d.xipos[b] - com
        I += (A * m.body_inertia[b]) @ A.T + m.body_mass[b] * (np.dot(r, r) * np.eye(3) - np.outer(r, r))
    w, V = np.linalg.eigh(R.T @ I @ R)
    if np.linalg.det(V) < 0:
        V[:, 0] *= -1
    return float(mass), R.T @ (com - at), np.maximum(w, 1e-7), quat(V)


def chain(m, d, stand, last):
    """The joints from the body `stand` to the body `last`, each as a link in the frame of the one before."""
    up, b = [], last
    while b != stand:
        if b == 0:
            sys.exit(f"{m.body(last).name} does not hang from {m.body(stand).name}")
        up.append(b)
        b = int(m.body_parentid[b])
    up.reverse()
    moves = [b for b in up if m.body_jntnum[b] > 0]
    owner = {}                                              # each body goes with the last moving link above it
    for b in range(1, m.nbody):
        c = b
        while c and c not in moves:
            c = int(m.body_parentid[c])
        if c:
            owner.setdefault(c, []).append(b)
    acts = {}
    for a in range(m.nu):
        if m.actuator_trntype[a] in (0, 1):
            acts[int(m.actuator_trnid[a, 0])] = a
    links, at, R = [], d.xpos[stand].copy(), d.xmat[stand].reshape(3, 3).copy()
    for b in moves:
        first, n = int(m.body_jntadr[b]), int(m.body_jntnum[b])
        for j in range(first, first + n):
            Rb = d.xmat[b].reshape(3, 3)
            here = d.xpos[b] + Rb @ m.jnt_pos[j]             # the link's frame stands on its joint's axis
            a, dof = acts.get(j), int(m.jnt_dofadr[j])
            most = None
            if m.jnt_actfrclimited[j]:
                most = float(m.jnt_actfrcrange[j, 1])
            if a is not None and m.actuator_forcelimited[a]:
                most = min(most or 1e9, float(m.actuator_forcerange[a, 1] * abs(m.actuator_gear[a, 0])))
            servo = a is not None and m.actuator_biastype[a] == mujoco.mjtBias.mjBIAS_AFFINE
            if most is None and a is not None and not servo and m.actuator_ctrllimited[a]:      # a motor: its most torque is its range
                most = float(m.actuator_ctrlrange[a, 1] * m.actuator_gainprm[a, 0] * abs(m.actuator_gear[a, 0]))
            mass, com, inertia, iq = lump(m, d, owner[b] if j == first + n - 1 else [], here, Rb)
            row = {"name": m.joint(j).name, "type": "hinge" if m.jnt_type[j] == mujoco.mjtJoint.mjJNT_HINGE else "slide",
                   "pos": R.T @ (here - at), "quat": quat(R.T @ Rb), "axis": m.jnt_axis[j],
                   "range": m.jnt_range[j] if m.jnt_limited[j] else [-2 * math.pi, 2 * math.pi], "torque": most,
                   "mass": mass, "com": com, "inertia": inertia, "iquat": iq,
                   "armature": float(m.dof_armature[dof]), "damping": float(m.dof_damping[dof]), "friction": float(m.dof_frictionloss[dof]),
                   "kp": float(m.actuator_gainprm[a, 0]) if servo else None, "kv": float(-m.actuator_biasprm[a, 2]) if servo else None}
            links.append({k: [round(float(x), 7) for x in v] if isinstance(v, (list, np.ndarray)) else (round(v, 7) if isinstance(v, float) else v) for k, v in row.items()})
            at, R = here, Rb
    R0 = d.xmat[last].reshape(3, 3)
    return links, R.T @ (d.xpos[last] - at), quat(R.T @ R0)


def take(path, name, out, stand, hands, hold, about):
    raw = open(path, "rb").read()
    m = mujoco.MjModel.from_xml_string(ElementTree.tostring(bare(path), encoding="unicode"))
    d = mujoco.MjData(m)
    for j, a in hold.items():
        d.qpos[m.joint(j).qposadr[0]] = a
    mujoco.mj_forward(m, d)
    given = json.load(open(about))[name] if about else {}
    robot = {"id": name, "name": given.get("name", name), "kind": given.get("kind", "two hands" if len(hands) > 1 else "one hand"), "about": given.get("about", ""),
             "model": {**given.get("model", {}), "file": os.path.join(os.path.basename(os.path.dirname(os.path.abspath(path))), os.path.basename(path)), "sha256": hashlib.sha256(raw).hexdigest()},
             "frame": f"The hands hang from {stand}, which stands still: x forward, y to the robot's left, z up. Metres, radians, kilograms, newtons. A turn is w x y z.",
             "held_still": {j: a for j, a in hold.items()}, "hands": {}}
    for side, last in hands.items():
        links, pos, q = chain(m, d, m.body(stand).id, m.body(last).id)
        g = given.get("hands", {}).get(side, {})
        for l, k in zip(links, g.get("gains") or [None] * len(links)):
            if k:
                l["kp"], l["kv"] = k
        robot["hands"][side] = {"links": links, "last": last, "wrist": {"pos": [round(float(x), 7) for x in pos], "quat": [round(float(x), 7) for x in q]}, "palm": g.get("palm")}
    for k in ("body", "figures", "guesses", "thick", "gains", "gains_why"):
        if k in given:
            robot[k] = given[k]
    save(robot, out)


def save(robot, out):
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    with open(out, "w") as f:
        f.write(pretty(robot) + "\n")
    show(robot)


def arm(name, out):
    rows = json.load(open(os.path.join(ROOT, "worlds/robots.json")))
    c = rows["chains"][name]
    said = next((a for a in rows["arms"] if a["id"] == name), {})
    figures = {k: {**said[old], "source": "worlds/robots.json"} for k, old in (("reach_mm", "reach_mm"), ("payload_kg", "payload_kg"), ("repeatability_mm", "repeat_mm")) if old in said}
    links = [{"name": f"joint {i + 1}", "type": "hinge", "pos": l["pos"], "quat": l["quat"], "axis": [0, 0, 1], "range": l["range"], "torque": l["torque"], "mass": l["mass"],
              "com": l["com"], "inertia": l["inertia"], "iquat": [1, 0, 0, 0], **{k: l[k] for k in ("armature", "damping", "friction", "kp", "kv")}} for i, l in enumerate(c["links"])]
    save({"id": name, "name": said.get("name", name), "kind": "one hand", "about": "A one-handed arm, taken from worlds/robots.json, which holds its figures and their sources.",
          "model": {"from": c.get("source", "worlds/robots.json")}, "frame": "As in worlds/robots.json: the arm's foot, z up.", "held_still": {},
          "hands": {"right": {"links": links, "last": "the last link", "wrist": {"pos": c["tool"]["pos"], "quat": c["tool"]["quat"]}, "palm": None, "start": c["start"]}},
          "thick": 0.05, "figures": figures, "guesses": []}, out)


def perfect(out, hands=1):
    """Six joints at one point. The figures are choices, made so that the hand itself is never what fails."""
    def link(k, kind, axis):
        far, most, kp, m = (2.0, 2000.0, 50000.0, 0.3) if kind == "slide" else (6.0, 100.0, 2000.0, 0.1)
        kv = 2 * math.sqrt(kp * (4.0 if kind == "slide" else 0.05))
        return {"name": k, "type": kind, "pos": [0, 0, 0], "quat": [1, 0, 0, 0], "axis": axis, "range": [-far, far], "torque": most, "mass": m, "com": [0, 0, 0],
                "inertia": [0.0005] * 3, "iquat": [1, 0, 0, 0], "armature": 0.0, "damping": 0.0, "friction": 0.0, "kp": kp, "kv": round(kv, 3)}
    links = [link(k, "slide", a) for k, a in (("along x", [1, 0, 0]), ("along y", [0, 1, 0]), ("up", [0, 0, 1]))] + [link(k, "hinge", a) for k, a in (("turn", [0, 0, 1]), ("tip", [0, 1, 0]), ("roll", [1, 0, 0]))]
    save({"id": "perfect", "name": "A hand that goes where it is told", "kind": "no robot",
          "about": "Position control in space and nothing else: 6 freedoms, 2,000 N and 100 N m at most, 50,000 N/m and 2,000 N m/rad stiff. What it does shows what the job needs; no robot is claimed.",
          "model": {"from": "cell/robot.py perfect; every figure is a choice"}, "frame": "The shop's: x and y on the bench, z up from it.", "held_still": {},
          "hands": {s: {"links": links, "last": "roll", "wrist": {"pos": [0, 0, 0], "quat": [0, 1, 0, 0]}, "palm": None, "start": [0.4, 0.0, 0.4, 0, 0, 0]} for s in ("right", "left")[:hands]},
          "thick": 0.012, "figures": {}, "guesses": []}, out)


def pretty(x, dent=0):
    """JSON with short lists on one line."""
    flat = json.dumps(x, ensure_ascii=False)
    if len(flat) + dent < 150 or not isinstance(x, (dict, list)):
        return flat
    pad = " " * (dent + 1)
    if isinstance(x, list):
        return "[\n" + ",\n".join(pad + pretty(v, dent + 1) for v in x) + "\n" + " " * dent + "]"
    return "{\n" + ",\n".join(pad + json.dumps(k) + ": " + pretty(v, dent + 1) for k, v in x.items()) + "\n" + " " * dent + "}"


def show(robot):
    for side, h in robot["hands"].items():
        far = sum(np.linalg.norm(l["pos"]) for l in h["links"][1:]) + np.linalg.norm(h["wrist"]["pos"])
        print(f"{robot['id']:<8} {side:<5} {len(h['links'])} joints, {far * 1000:.0f} mm from the first joint to the last link at full stretch")
        for l in h["links"]:
            print(f"    {l['name']:<28} {l['range'][0]:7.2f} to {l['range'][1]:5.2f}   most {l['torque']}   kp {l['kp']}  {l['mass']:.2f} kg")


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[0] == "show":
        for f in a[1:]:
            show(load(f))
    elif a[0] == "arm":
        arm(a[1], a[2])
    elif a[0] == "perfect":
        perfect(a[1], int(a[2]) if len(a) > 2 else 1)
    elif a[0] == "take":
        opt = {a[i][2:]: a[i + 1] for i in range(4, len(a) - 1, 2)}
        hold = {k: float(v) for k, v in (x.split("=") for x in opt.get("hold", "").split(",") if x)}
        take(a[1], a[2], a[3], opt["stand"], {s: opt[s] for s in ("right", "left") if s in opt}, hold, opt.get("about"))
    else:
        sys.exit(__doc__)
