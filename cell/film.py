"""Films and pictures of a whole build and teardown that really ran: it runs one trial of build.py again, keeps its states,
and draws them. Nothing is posed: every frame is a state that the physics reached.

  CELL_REV=B python3 cell/film.py run OUT ARM SENSE MM SEED KEEP.npz
  CELL_REV=B MUJOCO_GL=egl python3 cell/film.py draw KEEP.npz DIR FASTER [PART] [PARTS]      frames at 25 a second, FASTER times life
  python3 cell/film.py join KEEP.npz DIR OUT.mp4 build|teardown FFMPEG FONT                   the captions, with Pillow
  python3 cell/film.py sheet KEEP.npz DIR OUT.png build|teardown FONT                         one tall picture, six frames

The bench is drawn 30 mm lower than the physics has it, and the posts get legs, as in show.py.
"""
import json, os, subprocess, sys

SHORT = {"connectors, cord and earth into the box": "Connectors, cord and earth into the box (a bench does it)",
         "leads into the board's terminals": "Four leads into screw terminals (two hands)", "bond wire onto the lid": "Earth wire onto the lid (two hands)",
         "bond wire off the lid": "Undoing the lid's earth wire (two hands; a person cuts it)", "leads out of the board's terminals": "Leads out of the terminals (two hands)",
         "pads and transformers off the board": "Heat pads and transformers off the board", "connectors, cord and earth out of the box": "Connectors, cord and earth out of the box"}
WORDS = {                                     # the caption of each step, short enough for a phone
    "find the base": "The robot touches the rim to find the box", "board in": "Board goes in", "plug J1": "Panel plug goes in", "plug J2": "Mains plug goes in",
    "board screws in": "Six board screws", "lid on": "Lid goes on", "lid screws in": "Eight lid screws",
    "lid screws out": "Eight lid screws come out", "lid off": "Lid comes off", "lid off, wire cut by hand": "Lid off, after a person cuts the bond wire", "unplug J1": "Panel plug comes out", "unplug J2": "Mains plug comes out",
    "board screws out": "Six board screws come out", "board out": "Board comes out",
}
STATE = {"done": ("done", (30, 110, 70)), "failed": ("failed", (170, 40, 30)), "left": ("not attempted", (110, 110, 110))}


def run_one(out, arm, sense, mm, seed, keep):
    import numpy as np
    import build
    row, t = build.one((out, arm, sense, mm, seed, None, 0.04, None))
    if t is None:
        sys.exit(row["broke"] + row["at"])
    where = json.load(open(os.path.join(out, f"place-{build.REV}-{arm}.json")))
    np.savez_compressed(keep, when=np.array([f[0] for f in t.frames]), q=np.array([f[1] for f in t.frames], np.float32), tool=np.array([f[2] for f in t.frames]),
                        row=json.dumps(row), foot=np.array(where["foot"]), yaw=where["tool_turn"], shift=t.shift[:2], turn=t.turn)
    print(build.short(row))


def draw(keep, to, faster, part=0, parts=1):
    import numpy as np
    import mujoco
    import build, run, show
    k = np.load(keep)
    row = json.loads(str(k["row"]))
    m = build.model(row["arm"], tuple(k["foot"]), tuple(k["shift"]), float(k["turn"]), None, float(k["yaw"]))
    d = mujoco.MjData(m)
    t = build.Build.__new__(build.Build)
    t.m, t.yaw, t.ready = m, {}, False
    os.makedirs(to, exist_ok=True)
    when, step = k["when"], faster / 25.0
    picks = [int(np.searchsorted(when, s)) for s in np.arange(when[0], when[-1], step)]
    bench = [g for g in range(m.ngeom) if m.geom_matid[g] == m.material("bench").id]
    for g in bench:
        m.geom_pos[g][2] = -m.geom_size[g][2] - 0.0002
    m.vis.global_.offwidth, m.vis.global_.offheight = 1080, 1080
    r = mujoco.Renderer(m, 1080, 1080)
    c, o = mujoco.MjvCamera(), mujoco.MjvOption()
    mid = run.NEST + np.array([0.15, 0.086, 0.05])
    c.lookat[:], c.distance, c.azimuth, c.elevation = mid, 0.78, 212, -36
    last = None
    for n, i in enumerate(picks):
        if n % parts != part:
            continue
        tool = str(k["tool"][min(i, len(when) - 1)])
        if tool != last:
            t.tool_is(tool)
            last = tool
        d.qpos[:] = k["q"][min(i, len(when) - 1)]
        mujoco.mj_forward(m, d)
        r.update_scene(d, c, o)
        for at, half, turn in show.legs(m, d):
            mujoco.mjv_initGeom(r.scene.geoms[r.scene.ngeom], mujoco.mjtGeom.mjGEOM_BOX, half, at, turn.flatten(), np.array([0.80, 0.80, 0.78, 1], np.float32))
            r.scene.ngeom += 1
        r.scene.flags[mujoco.mjtRndFlag.mjRND_SKYBOX] = 0
        px = r.render().copy()
        px[(px == 0).all(axis=2)] = 255
        show.png(os.path.join(to, f"{n:05d}.png"), px)
    if part == 0:
        json.dump([float(when[min(i, len(when) - 1)]) for i in picks], open(os.path.join(to, "when.json"), "w"))


def steps(keep, phase):
    import zipfile, ast
    with zipfile.ZipFile(keep) as z:           # the row alone, without NumPy
        raw = z.read("row.npy")
    head = 10 + int.from_bytes(raw[8:10], "little")
    row = json.loads(raw[head:].decode("utf-32-le").rstrip("\0"))
    return row, [s for s in row[phase] if s["did"] != "not attempted"]


def left(row, phase):
    """The steps of this part that the robot did not try, in short words."""
    return [SHORT.get(s["step"], s["step"]) for s in row[phase] if s["did"] == "not attempted"]


def caption(im, font, title, word, tint, foot):
    from PIL import Image, ImageDraw, ImageFont
    page = Image.new("RGB", (1080, 1350), "white")
    page.paste(im, (0, 170))
    p = ImageDraw.Draw(page)
    big, small = ImageFont.truetype(font, 58), ImageFont.truetype(font, 36)
    for f in (big, small):
        try:
            f.set_variation_by_axes([650 if f is big else 450])
        except Exception:
            pass
    size = 58
    while p.textlength(title, font=big) > 1000 and size > 34:
        size -= 2
        big = ImageFont.truetype(font, size)
    p.text((40, 30), title, font=big, fill=(20, 24, 28))
    p.text((40, 108), word, font=small, fill=tint)
    p.text((40, 1272), foot, font=small, fill=(70, 76, 82))
    return page


def verdicts(keep, phase):
    """What the judge said of each step, from KEEP.said.json (the crate's own words)."""
    path = keep.replace(".npz", ".said.json")
    if not os.path.exists(path):
        sys.exit(f"{path} is not there: judge the row first (cell build ROOT OUT FILE), so that no step is called done unjudged")
    return {s["step"]: s for s in json.load(open(path))["steps"] if s["phase"] == phase}


def frames(keep, folder, phase):
    row, got = steps(keep, phase)
    said, when = verdicts(keep, phase), json.load(open(os.path.join(folder, "when.json")))
    out = []
    for n, t in enumerate(when):
        for s in got:
            if s["from_s"] <= t < s["from_s"] + s["seconds"] + 0.05:
                # finding the box is a help and no step of the build, so the judge does not count it
                v = {"done": s["did"] == "done", "why": s["why"]} if s["step"] == "find the base" else said[s["step"]]
                out.append((n, t, s, "done" if v["done"] else "failed", v.get("why", "")))
                break
    return row, got, out


def foot(row, t, t0):
    how = "touch" if row["sense"] == "touch" else "no touch"
    return f"Revision {row['rev']}, {row['arm'].upper()} arm, box {row['mm']:g} mm off, {how}, {t - t0:.0f} s"


def join(keep, folder, to, phase, ffmpeg, font):
    from PIL import Image, ImageDraw, ImageFont
    row, got, all_ = frames(keep, folder, phase)
    t0 = got[0]["from_s"]
    p = subprocess.Popen([ffmpeg, "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1080x1350", "-r", "25", "-i", "-", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "26", "-preset", "medium", "-movflags", "+faststart", to], stdin=subprocess.PIPE)
    page = None
    for n, t, s, state, why in all_:
        at_end = t > s["from_s"] + s["seconds"] - 1.6
        word, tint = (STATE[state][0] + (": " + why if state == "failed" and why else ""), STATE[state][1]) if at_end or s is got[-1] and t > s["from_s"] + s["seconds"] - 3 else ("", (0, 0, 0))
        page = caption(Image.open(os.path.join(folder, f"{n:05d}.png")), font, WORDS.get(s["step"], s["step"]), word, tint, foot(row, t, t0))
        p.stdin.write(page.tobytes())
    for _ in range(38):
        p.stdin.write(page.tobytes())
    if left(row, phase):                    # the last picture says what was not tried
        f = lambda size: ImageFont.truetype(font, size)
        page = Image.new("RGB", (1080, 1350), "white")
        d = ImageDraw.Draw(page)
        d.text((60, 120), "Not tried by the robot", font=f(64), fill=(20, 24, 28))
        for k, name in enumerate(left(row, phase)):
            d.text((60, 260 + 70 * k), name, font=f(40), fill=(70, 76, 82))
        for _ in range(75):
            p.stdin.write(page.tobytes())
    p.stdin.close()
    p.wait()
    print(to, len(all_), "frames")


def sheet(keep, folder, to, phase, font, at=None):
    """Two across and as many down as there are steps: each a frame from the middle of its step, with its verdict."""
    from PIL import Image, ImageDraw, ImageFont
    row, got, all_ = frames(keep, folder, phase)
    share = {"find the base": 0.5, "board in": 0.80, "lid on": 0.70, "lid off": 0.45, "board out": 0.45, "unplug J1": 0.62, "unplug J2": 0.62, "plug J1": 0.62, "plug J2": 0.62}
    pick = []
    for s in got:
        want = s["from_s"] + s["seconds"] * (at or {}).get(s["step"], share.get(s["step"], 0.55))
        mine = [a for a in all_ if a[2] is s]
        pick.append(min(mine, key=lambda a: abs(a[1] - want)))
    w, h, top = 700, 700, 150
    rows = (len(pick) + 1) // 2
    skipped = left(row, phase)
    foot_h = 80 + 54 * len(skipped) if skipped else 0
    page = Image.new("RGB", (2 * w + 60, 130 + rows * (h + top) + 20 + foot_h), "white")
    p = ImageDraw.Draw(page)
    f = lambda size: ImageFont.truetype(font, size)
    p.text((30, 30), f"Revision {row['rev']}, {'the build' if phase == 'build' else 'the teardown'}", font=f(64), fill=(20, 24, 28))
    for k, (n, t, s, state, why) in enumerate(pick):
        x, y = 20 + (k % 2) * (w + 20), 130 + (k // 2) * (h + top)
        title, size = f"{k + 1}. {WORDS.get(s['step'], s['step'])}", 40
        while p.textlength(title, font=f(size)) > w - 20 and size > 24:
            size -= 1
        p.text((x + 10, y + 6), title, font=f(size), fill=(20, 24, 28))
        p.text((x + 10, y + 58), f"{STATE[state][0]}, {s['seconds']:.0f} s", font=f(34), fill=STATE[state][1])
        page.paste(Image.open(os.path.join(folder, f"{n:05d}.png")).resize((w, h), Image.LANCZOS), (x, y + 110))
    y = 130 + rows * (h + top) + 10
    if skipped:
        p.text((30, y), "Not tried by the robot", font=f(40), fill=(20, 24, 28))
        for k, name in enumerate(skipped):
            p.text((30, y + 58 + 54 * k), name, font=f(34), fill=(70, 76, 82))
    page.save(to, optimize=True)
    print(to, page.size)


if __name__ == "__main__":
    a = sys.argv[2:]
    if sys.argv[1] == "run":
        run_one(a[0], a[1], a[2], float(a[3]), int(a[4]), a[5])
    elif sys.argv[1] == "draw":
        draw(a[0], a[1], float(a[2]), *(int(x) for x in a[3:5]))
    elif sys.argv[1] == "join":
        join(*a[:6])
    elif sys.argv[1] == "sheet":
        sheet(*a[:5])
