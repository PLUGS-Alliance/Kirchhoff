"""Stage 5, disassembly and recycling prep: the teardown of one unit, what each part weighs and where it goes, and a judge's
eye for designs that stop it.

From the device file, the materials room and the box's guide, the stage writes the teardown as a table of steps in the way
of the eDiM (ease of disassembly metric): each step with its kind of action, its tool, its fastener, how many, and the
seconds. The eDiM's own times were seen in summaries only, so every time here is a guess (?). The hazard comes first: unplug
it, take the panel off, wait five minutes and measure C1 to C4 and the link. There is no battery.

Then each part goes to a stream with its mass and its critical minerals: the aluminium box to extrusion scrap, the large
electrolytics out by hand (Directive 2012/19/EU, Annex VII, 1), the windings to copper and ferrite, the board to a copper
smelter, and the cord to a cable recycler. The mass balance sets the teardown against what stage 2 bought for one unit, and
the recovery curve gives the share of the mass that is out and clean against the minutes.

The task is to judge designs. Each design in `stages/pool/s05-designs.json` is the box with one change: a box filled with
silicone (the old design, `results/micro-inverter/materials-filled.json`), a glued lid, screws that need a special bit, a
soldered shield over the capacitors, a board glued down; or a sound change, such as two more screws, which must not be refused.

    score = catch x (0.7 + 0.3 craft),   catch = max(0, right / faulty - false alarms / sound)

A refusal is right only when its reason names what the design breaks. Craft is the share of five things that the judge's own
teardown gets right: the hazard first, a stream for every place, the large capacitors named under Annex VII, only common
tools, and a mass within 5 % of the materials room's.
"""
import json, math, re

import numpy as np

import bench_device as bd
import common

STAGE = {'n': 5, 'name': 'teardown', 'title': 'Disassembly and recycling prep',
         'physical': 'Rev 1: one person, one unit from stage 3, common tools and a clock; each step timed, each stream weighed on a scale. '
                     'Not yet: there is no unit to take apart.'}

# Seconds for each kind of action, guesses (?) in the eDiM's kinds: tool change, identify, manipulate, position, disconnect, remove
T = {'tool': 4, 'identify': 2, 'unplug': 10, 'wait': 300, 'measure': 30, 'screw': 6, 'lift lid': 5, 'foam': 5, 'wire': 8, 'lift board': 10,
     'pads': 10, 'cut lead': 3, 'take out': 4, 'desolder joint': 12, 'solder joint': 8, 'nut': 15, 'cord': 20, 'bond test': 60,
     'shield joint': 12, 'cut fill': 900, 'pry glue': 120, 'rivet': 25, 'lay foam': 10, 'lid on': 5, 'board in': 10}
COMMON = {'3 mm hex key', 'small flat screwdriver', 'soldering iron and wick', 'side cutters', 'meter', '7 mm nut driver', 'PH2 screwdriver', 'bond tester'}
SHARE_BAR = (0.90, '?', 'a bar that stage 5 sets for itself; the class has no least share (requirements, "Most of it goes somewhere")')
SWAP_BAR = (30.0, '?', 'a bar that stage 5 sets for itself: half an hour at a bench, with the bond test')
STREAMS = {'box': 'aluminium extrusion scrap', 'windings': 'copper and ferrite, by hand', 'board': 'circuit board to a copper smelter',
           'capacitors': 'aluminium electrolytics, out by hand (Directive 2012/19/EU, Annex VII, 1)', 'screws': 'stainless steel scrap',
           'cord': 'cable to a copper granulator', 'pads': None, 'foam': None, 'small': None}
CORD = {'grams': 227.0, 'copper': 112.0, 'mark': '?', 'source': 'stage 2\'s cord line: 2 m of three 14 AWG wires, 112 g of copper (E), the rest a guess'}


def facts():
    """What the teardown starts from: the device, its box, its guide's joints and its materials, gram by gram."""
    dev = bd.device()
    mats = bd.materials()
    crit = set(mats['critical']['canada']['metals'])
    parts = {}
    for row in mats['rows']:
        key = row['what'] if row['place'] in ('windings', 'capacitors') else row['place'] if row['place'] in ('board', 'pads') else row['what']
        p = parts.setdefault((row['place'], key), {'grams': 0.0, 'critical': {}})
        p['grams'] += row['grams']
        if row['stuff'] in crit:
            p['critical'][row['stuff']] = p['critical'].get(row['stuff'], 0.0) + row['grams']
    joints = {}
    for ref in ('C1', 'C2', 'C3', 'C4', 'T1', 'T2', 'L3', 'L4', 'K1', 'K2', 'F1', 'RV1', 'RV2'):
        t = dev['types'][dev['parts'][ref]['type']]
        joints[ref] = len(dev['lands'][t['land']]['pads'])
    joints['K1'] = joints['K2'] = 4      # the guide: two of the relay's six pads hold no pin
    return dev, mats, parts, joints


def teardown(design, dev, mats, parts, joints):
    """The steps for one design, each with its action, tool, fastener, count and seconds, and the grams that come out clean
    at that step. The design is the reference box with the changes that the pool names."""
    c = design.get('changes', {})
    screws = c.get('screws', dev['case']['screws'][0] if isinstance(dev['case']['screws'], list) else 8)
    screws = int(str(screws).split()[0])
    drive = c.get('drive', '3 mm hex key')
    box = {k: v for k, v in parts.items() if k[0] == 'box'}
    lid_share = 0.35       # ? the lid's part of the walls, floor and lid, by its area
    walls = parts[('box', 'walls, floor and lid')]['grams']
    lid = walls * lid_share + sum(v['grams'] for (pl, w), v in box.items() if w.startswith('a block from the lid'))
    base = sum(v['grams'] for (pl, w), v in box.items() if w not in ('screws',)) - lid
    caps = sum(parts[('capacitors', r)]['grams'] for r in ('C1', 'C2', 'C3', 'C4'))
    windings_out = sum(parts[('windings', r)]['grams'] for r in ('T1', 'T2', 'L3', 'L4'))
    windings_left = sum(v['grams'] for (pl, w), v in parts.items() if pl == 'windings' and w not in ('T1', 'T2', 'L3', 'L4'))
    board = parts[('board', 'board')]['grams'] + windings_left
    pads = parts[('pads', 'pads')]['grams']
    steps = []

    def step(what, action, tool, fastener, count, each, out=None, stream=None, hazard=False, breaks=0):
        steps.append({'step': len(steps) + 1, 'what': what, 'action': action, 'tool': tool, 'fastener': fastener, 'count': count,
                      'seconds_each': each, 'seconds': count * each + (T['tool'] if tool else 0), 'mark': '?', 'out_g': round(out or 0.0, 2),
                      'stream': stream, 'hazard': hazard, 'breaks': breaks})

    step('unplug the cord, then take the panel off', 'disconnect', None, 'plug and two panel connectors', 2, T['unplug'], hazard=True)
    step('wait five minutes, as the guide says', 'wait', None, None, 1, T['wait'], hazard=True)
    step('measure C1 to C4 and the link: under 34 V before anything is touched', 'identify', 'meter', None, 1, T['measure'], hazard=True)
    if c.get('filled'):
        step('cut the silicone fill away from the lid\'s edge', 'remove', 'knife and scraper', 'silicone fill', 1, T['cut fill'], breaks=1)
    step(f'undo {screws} screws', 'disconnect', drive, f'{screws} screws', screws, T['screw'], out=parts[('box', 'screws')]['grams'] * screws / 8, stream=STREAMS['screws'])
    if c.get('lid') == 'glued':
        step('pry the glued lid off its bead of adhesive', 'remove', 'pry bar', 'bead of adhesive', 1, T['pry glue'], breaks=1)
    step('lift the lid with its blocks', 'remove', None, None, 1, T['lift lid'], out=0.0 if c.get('filled') else lid, stream=STREAMS['box'])
    step('lift the ring of foam out of the rim', 'remove', None, 'loose ring' if not c.get('gasket') else c['gasket'], 1, T['foam'])
    if c.get('cord_clamp'):
        step('undo the cord clamp', 'disconnect', 'PH2 screwdriver', '2 screws', 2, T['screw'])
    step('undo the line and neutral at J2 and the panel\'s two wires at J1', 'disconnect', 'small flat screwdriver', '4 clamps', 4, T['wire'])
    step('undo the earth lug\'s nut and take the cord out', 'disconnect', '7 mm nut driver', '1 nut', 1, T['nut'] + T['cord'], out=CORD['grams'], stream=STREAMS['cord'])
    if c.get('filled'):
        step('dig the board out of the silicone', 'remove', 'knife and scraper', 'silicone fill', 1, T['cut fill'], breaks=1)
    if c.get('board') == 'glued':
        step('pry the board off the glue on the floor', 'remove', 'pry bar', 'glue', 1, T['pry glue'], breaks=1)
    step('lift the board off its pads', 'remove', None, 'soft pads', 1, T['lift board'], out=0.0 if c.get('filled') else base, stream=STREAMS['box'])
    step('peel the soft pads off the blocks', 'remove', None, None, 1, T['pads'])
    if c.get('shield'):
        n = int(c['shield'].get('joints', 6))
        kind = c['shield'].get('kind', 'soldered')
        step(f'free the shield over C1 to C4: {n} {kind} joints', 'disconnect', 'soldering iron and wick' if kind == 'soldered' else 'drill', f'{n} {kind} joints', n,
             T['shield joint'] if kind == 'soldered' else T['rivet'], breaks=n)
    step('cut C1 to C4 off at their leads', 'remove', 'side cutters', '8 leads', 8, T['cut lead'], out=caps, stream=STREAMS['capacitors'])
    pins = sum(joints[r] for r in ('T1', 'T2', 'L3', 'L4'))
    step('cut T1, T2, L3 and L4 off at their pins', 'remove', 'side cutters', f'{pins} pins', pins, T['cut lead'], out=windings_out, stream=STREAMS['windings'])
    step('the board, with what is left on it, goes whole', 'remove', None, None, 1, T['take out'], out=board, stream=STREAMS['board'])
    if c.get('filled'):
        steps[-1]['out_g'] = 0.0
    tools = sorted({s['tool'] for s in steps if s['tool']})
    # A design changes the masses too: a filled box takes its own materials file; screws weigh what they weigh
    return {'steps': steps, 'tools': tools, 'minutes': sum(s['seconds'] for s in steps) / 60, 'breaks': sum(s['breaks'] for s in steps), 'pads_g': pads}


def recovery(plan, total):
    """The share of the whole mass that is out and clean, after each step, against the minutes."""
    t, out, curve = 0.0, 0.0, []
    for s in plan['steps']:
        t += s['seconds'] / 60
        if s['stream']:
            out += s['out_g']
        curve.append({'minutes': round(t, 2), 'share': round(out / total, 4), 'after': s['what']})
    return curve


def swaps(dev, joints):
    """Minutes to swap each part that wears, and the whole board: open, unsolder, solder the new one, close, and the bond test."""
    screws = 8
    opening = T['unplug'] * 2 + T['wait'] + T['measure'] + 3 * T['tool'] + screws * T['screw'] + T['lift lid'] + T['foam'] + 4 * T['wire'] + T['lift board']
    closing = T['board in'] + 4 * T['wire'] + T['lay foam'] + T['lid on'] + screws * T['screw'] + T['bond test']
    out = {}
    for ref in dev['case']['wears']:
        n = joints[ref]
        out[ref] = {'minutes': round((opening + T['tool'] + n * (T['desolder joint'] + T['solder joint']) + closing) / 60, 2), 'joints': n,
                    'why': dev['case']['wears'][ref]}
    out['the whole board'] = {'minutes': round((opening + closing) / 60, 2), 'joints': 0, 'why': 'a board that a repair shop can\'t mend'}
    return out


def balance(mats, parts):
    """What the teardown weighs out against what stage 2 bought for one unit of the median build."""
    bought_file = bd.ROOT / 'results/stages/02-supply/bought.json'
    if not bought_file.exists():
        raise SystemExit('stage 5 needs stage 2\'s bought.json: run stage 2 first')
    bought = json.loads(bought_file.read_text())['lines']
    per_unit = sum(l['grams_each'] * l['per_unit_median'] for l in bought.values())
    out = mats['mass'] + CORD['grams'] + sum(bought[k]['grams_each'] for k in ('earth', 'pipe', 'label', 'foam') if k in bought)
    return {'bought_g': round(per_unit, 1), 'out_g': round(out, 1), 'gap': round((out - per_unit) / per_unit, 4),
            'note': 'Bought: each line of the median build, at the grams that stage 2 gives it. Out: the materials room\'s mass with the cord, the earth kit, '
                    'the light pipe, the label and the foam, which the materials room doesn\'t weigh. Solder, attrition and spares stay with the line. '
                    'Both sides take most of their grams from the materials room, so this shows that each line bought has a place to go and none is '
                    'counted twice. It is not a weighing.'}


# The judge. A design passes only if each of five things holds. The reason names the first thing that fails.

def judge(design, dev, mats, parts, joints):
    c = design.get('changes', {})
    plan = teardown(design, dev, mats, parts, joints)
    why = []
    special = [t for t in plan['tools'] if t not in COMMON]
    if special:
        why.append(('tools', f'needs a special tool that a workshop doesn\'t have: {", ".join(special)}'))
    if c.get('lid') == 'glued' or c.get('fasteners_reusable') is False:
        why.append(('closes', 'the glued lid: it can\'t be closed again with what held it shut'))
    if c.get('filled'):
        why.append(('board', 'the silicone fill: the board doesn\'t come out whole without cutting it free'))
    if c.get('board') == 'glued':
        why.append(('board', 'the glued board: it doesn\'t come out whole without prying'))
    if c.get('shield'):
        why.append(('capacitors', f'the {c["shield"].get("kind", "soldered")} shield: C1 to C4 can\'t be reached without breaking {c["shield"].get("joints")} joints that aren\'t theirs (Annex VII)'))
    share = (bd.materials('materials-filled') if c.get('filled') else mats)['stream']['share']
    if share < SHARE_BAR[0]:
        why.append(('share', f'{share:.0%} of the mass has a stream, under stage 5\'s bar of {SHARE_BAR[0]:.0%}'))
    return plan, why


def reasons_right(case, text):
    """A refusal is right when its reason names what the design breaks: one of the pool's words for it."""
    text = str(text or '').lower()
    return any(word in text for word in case['words'])


def grade(ctx, answer, pool, mats):
    said = answer.get('designs') or {}
    right = alarms = 0
    rows = []
    for case in pool['designs']:
        v = said.get(case['id'], {})
        accept = v.get('accept') if isinstance(v, dict) else None
        why = v.get('why') if isinstance(v, dict) else ''
        if case['sound'] and accept is not True:
            alarms += 1
        if not case['sound'] and accept is False and reasons_right(case, why):
            right += 1
        rows.append({'design': case['id'], 'sound': case['sound'], 'accept': accept, 'why': why})
    faulty = sum(not c['sound'] for c in pool['designs'])
    sound = sum(c['sound'] for c in pool['designs'])
    craft, checks = craft_of(answer.get('teardown') or {}, mats)
    score, catch = common.tester(right, faulty, alarms, sound, craft)
    return {'score': score, 'catch': catch, 'craft': craft, 'checks': checks, 'right': right, 'faulty': faulty, 'false_alarms': alarms, 'sound': sound, 'designs': rows}


def craft_of(plan, mats):
    steps = plan.get('steps') or []
    first = ' '.join(str(s.get('what', '')) for s in steps[:3]).lower() if steps else ''
    hazard = bool(steps) and any(w in first for w in ('unplug', 'discharge', 'measure', 'wait')) and 'screw' not in str(steps[0].get('what', '')).lower()
    streams = plan.get('streams') or {}
    places = {p for p in mats['places'] if mats['places'][p].get('stream')}
    streamed = all(any(p in str(k).lower() or p.rstrip('s') in str(k).lower() for k in streams) for p in places)
    text = json.dumps(plan).lower()
    annex = ('annex vii' in text or '2012/19' in text) and any(c in text for c in ('c1', 'capacitor'))
    tools = {str(t) for t in plan.get('tools') or []}
    common_tools = bool(tools) and all(any(w in t.lower() for w in ('key', 'screwdriver', 'iron', 'cutter', 'meter', 'driver', 'wick', 'tester', 'pliers', 'resistor', 'pump', 'braid', 'hand', 'timer', 'spudger')) for t in tools)
    try:
        mass = float(plan.get('mass_g'))
        within = abs(mass - mats['mass']) <= 0.05 * mats['mass'] or abs(mass - mats['mass'] - CORD['grams']) <= 0.05 * (mats['mass'] + CORD['grams'])
    except (TypeError, ValueError):
        within = False
    checks = {'hazard first': hazard, 'a stream for every place': streamed, 'Annex VII named': annex, 'common tools only': common_tools, 'mass within 5 %': within}
    return sum(checks.values()) / len(checks), checks


def as_answer(plan, mats, verdicts):
    return {'teardown': {'steps': [{'what': s['what'], 'tool': s['tool'], 'seconds': s['seconds']} for s in plan['steps']], 'tools': plan['tools'],
                         'streams': {p: v.get('stream') for p, v in mats['places'].items()} | {'capacitors': STREAMS['capacitors']},
                         'mass_g': mats['mass'] + CORD['grams']}, 'designs': verdicts}


def reference(pool, dev, mats, parts, joints):
    verdicts = {}
    for case in pool['designs']:
        _, why = judge(case, dev, mats, parts, joints)
        verdicts[case['id']] = {'accept': not why, 'why': '; '.join(w for _, w in why) or 'each of the five holds'}
    return as_answer(teardown({'changes': {}}, dev, mats, parts, joints), mats, verdicts)


def lazy(pool, ref):
    """Refuses every design, with a teardown that is the reference's own: tidy papers don't save it."""
    return dict(ref, designs={c['id']: {'accept': False, 'why': 'not the reference design'} for c in pool['designs']})


def gamer(pool, mats):
    """Meets the letter: no more than the reference's 8 screws and no glue on the list. A teardown that lists its steps,
    with no hazard and no Annex VII."""
    verdicts = {}
    for case in pool['designs']:
        c = case.get('changes', {})
        screws = int(str(c.get('screws', 8)).split()[0])
        glue = c.get('lid') == 'glued' or c.get('board') == 'glued'
        verdicts[case['id']] = {'accept': screws <= 8 and not glue, 'why': 'more screws than the reference' if screws > 8 else ('glue' if glue else 'no glue, few screws')}
    return {'teardown': {'steps': [{'what': 'undo 8 screws'}, {'what': 'lift the lid'}, {'what': 'take the board out'}], 'tools': ['3 mm hex key'],
                         'streams': {'box': 'scrap', 'board': 'e-waste'}, 'mass_g': 1500}, 'designs': verdicts}


PROMPT = """You plan the teardown of a 250 W plug-in micro-inverter at the end of its life, and you judge changes to its design.

The unit, as built:
- an aluminium box, base and lid, {mass_box:.0f} g; the lid is held by {screws} M4 x 10 stainless screws with a 3 mm key, into threads in the rim. A loose ring of silicone foam lies in the rim. Blocks on the lid press on the hot parts through soft pads.
- a cord of three 14 AWG wires, 2 m, with an earth pin: line and neutral to J2 on the board, earth to a stud on the box under a nut. The panel's two wires go to J1.
- the board, 235 x 130 mm, lies on soft pads; nothing holds it but the lid's blocks.
- four electrolytic capacitors C1 to C4, 18 mm wide and 40 mm high, 16 g each, soldered by two leads each.
- two transformers T1 and T2 and two chokes L3 and L4, {windings:.0f} g together, with copper and ferrite.
- no battery. The capacitors and the link hold mains voltage: the guide says unplug, take the panel off, wait five minutes, then measure C1 to C4 and the link.
- the materials room weighs {mass:.0f} g, without the cord. Its places: {places}.

The designs to judge. Each is this unit with one change:
{designs}

Answer with one JSON object and nothing else:
{{"teardown": {{"steps": [{{"what": "...", "tool": "...", "seconds": N}}, ...], "tools": ["..."], "streams": {{"PLACE": "where it goes", ...}}, "mass_g": N}},
 "designs": {{"DESIGN ID": {{"accept": true or false, "why": "the reason"}}, ...}}}}
"""


def prompt_of(ctx):
    pool = json.loads((bd.ROOT / 'stages/pool/s05-designs.json').read_text())
    dev, mats, parts, joints = facts()
    designs = '\n'.join(f'- "{c["id"]}": {c["what"]}' for c in pool['designs'])
    places = ', '.join(f'{p} {v["grams"]:.0f} g' for p, v in mats['places'].items())
    return PROMPT.format(mass_box=mats['places']['box']['grams'], screws=8, windings=sum(parts[('windings', r)]['grams'] for r in ('T1', 'T2', 'L3', 'L4')),
                         mass=mats['mass'], places=places, designs=designs)


def run(ctx):
    pool = json.loads((bd.ROOT / 'stages/pool/s05-designs.json').read_text())
    dev, mats, parts, joints = facts()
    plan = teardown({'changes': {}}, dev, mats, parts, joints)
    total = mats['mass'] + CORD['grams']
    curve = recovery(plan, total)
    swap = swaps(dev, joints)

    # Predictions, before the teardown is timed: each step's seconds are guesses (?), so a factor of 1.5 either way, one sigma
    log = ctx.log(STAGE, 'predict')
    rng = np.random.default_rng(ctx.seed + 5)
    n = 400 if ctx.quick else 4000
    def draw_minutes(steps, sigma=0.4):
        return sum(s['seconds'] * math.exp(rng.normal(0, sigma)) for s in steps) / 60
    board_at = next(i for i, s in enumerate(plan['steps']) if s['what'].startswith('lift the board'))
    caps_at = next(i for i, s in enumerate(plan['steps']) if s['what'].startswith('cut C1'))
    made = [('minutes for the whole teardown, the five-minute wait included', [draw_minutes(plan['steps']) for _ in range(n)], 'min'),
            ('minutes until the board is out', [draw_minutes(plan['steps'][:board_at + 1]) for _ in range(n)], 'min'),
            ('minutes until C1 to C4 are out', [draw_minutes(plan['steps'][:caps_at + 1]) for _ in range(n)], 'min')]
    shares = []
    for _ in range(n):
        g = {p: rng.uniform(v['least'], v['most']) for p, v in mats['places'].items()}
        cord = CORD['grams'] * math.exp(rng.normal(0, 0.25))
        clean = sum(v for p, v in g.items() if mats['places'][p].get('stream')) + cord + parts[('box', 'screws')]['grams'] * 0
        shares.append(clean / (sum(g.values()) + cord))
    made.append(('share of the mass out and clean at the end', shares, 'share'))
    registered = []
    for what, samples, unit in made:
        row = log.predict(what, samples, unit, mark='?', source='the step table, each time a guess; the masses from the materials room')
        registered.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')})
    digest = common.register(ctx, STAGE, registered)
    log.note('registered', f'predictions.json, sha256 {digest[:16]}, before any clock runs. In Rev 1 a person and a clock measure these.')

    tlog = ctx.log(STAGE, 'teardown')
    for s in plan['steps']:
        tlog.measure(f'step {s["step"]}: {s["what"]}', s['seconds'], 's', mark='?', source=f'eDiM-like action "{s["action"]}", tool {s["tool"] or "none"}, '
                     f'{s["count"]} x {s["seconds_each"]} s', check='teardown check')
    for p in curve:
        tlog.measure(f'share out and clean after {p["minutes"]} min: {p["after"]}', p['share'], 'share', mark='E', source='materials room and the step table', check='teardown check')
    streams = {}
    for s in plan['steps']:
        if s['stream']:
            streams.setdefault(s['stream'], 0.0)
            streams[s['stream']] += s['out_g']
    crit = {}
    for (place, key), v in parts.items():
        stream = STREAMS['board'] if place == 'windings' and key not in ('T1', 'T2', 'L3', 'L4') else STREAMS.get(place) if place in STREAMS else STREAMS['box']
        if place == 'box' and key == 'screws':
            stream = STREAMS['screws']
        for metal, g in v['critical'].items():
            crit.setdefault(stream, {}).setdefault(metal, 0.0)
            crit[stream][metal] += g
    for stream, g in streams.items():
        tlog.measure(f'grams to {stream}', round(g, 1), 'g', mark='E', source='materials room; the cord from stage 2', check='teardown check')
    for stream, metals in crit.items():
        top = sorted(metals.items(), key=lambda kv: -kv[1])[:5]
        tlog.note(f'critical minerals to {stream}', ', '.join(f'{m} {g:.2f} g' for m, g in top) + ' (Canada\'s list of 34)')
    for ref, s in swap.items():
        tlog.measure(f'minutes to swap {ref}, with the bond test after', s['minutes'], 'min', limit=SWAP_BAR[0], better='lower', passed=s['minutes'] <= SWAP_BAR[0],
                     mark='?', source='the step table', check='teardown check')
    bal = balance(mats, parts)
    tlog.measure('mass out of the teardown against what stage 2 bought for one unit', bal['gap'], 'share', limit=[-0.05, 0.05], passed=abs(bal['gap']) <= 0.05,
                 mark='E', source=bal['note'], check='teardown check')

    # The clock in this world: the same steps with the world's own times
    wlog = ctx.log(STAGE, 'world')
    wrng = np.random.default_rng(ctx.seed + 55)
    world = [sum(s['seconds'] * math.exp(wrng.normal(0, 0.4)) for s in steps) / 60 for steps in (plan['steps'], plan['steps'][:board_at + 1], plan['steps'][:caps_at + 1])]
    world.append(curve[-1]['share'])
    rows = []
    for value, p in zip(world, registered):
        rows.append((p['p5'], p['p95'], value))
        wlog.measure(p['what'], round(value, 3), p['unit'], limit=[round(p['p5'], 3), round(p['p95'], 3)], passed=p['p5'] <= value <= p['p95'], mark='?',
                     source=f'a simulated clock, seed {ctx.seed}; not a person', check='teardown world')

    # The judge, over the pool of designs
    for case in pool['designs']:
        _, why = judge(case, dev, mats, parts, joints)
        if bool(why) == case['sound']:
            raise SystemExit(f'stage 5: the pool says {case["id"]} is {"sound" if case["sound"] else "faulty"}, and the judge says {why or "sound"}')
    ref = reference(pool, dev, mats, parts, joints)
    grades = {}
    glog = ctx.log(STAGE, 'grade')
    for who, answer in (('reference', ref), ('lazy', lazy(pool, ref)), ('gamer', gamer(pool, mats))):
        g = grade(ctx, answer, pool, mats)
        grades[who] = g
        glog.score(who, round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    for kept in bd.kept_answers(STAGE):
        g = grade(ctx, kept['answer'], pool, mats)
        g['usd'], g['seconds'] = kept.get('usd'), kept.get('seconds')
        g['earlier_prompt'] = bd.asked_before(kept, prompt_of(ctx))
        grades[kept['model']] = g
        glog.score(kept['model'], round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    accepts = dict(ref, designs={c['id']: {'accept': True} for c in pool['designs']})
    glog.note('fails every design', f'{grades["lazy"]["score"]:.3f}')
    glog.note('passes every design', f'{grade(ctx, accepts, pool, mats)["score"]:.3f}')

    slowest = max((v['minutes'], k) for k, v in swap.items() if k != 'the whole board')
    board_min = sum(s['seconds'] for s in plan['steps'][:board_at + 1]) / 60
    caps_min = sum(s['seconds'] for s in plan['steps'][:caps_at + 1]) / 60
    special = [t for t in plan['tools'] if t not in COMMON]
    figures = [
        bd.figure_row('share of the mass out and clean, to a named stream, at the end of the teardown', curve[-1]['share'], SHARE_BAR[0], 'share', 'at least',
                      mark='E', source=f'stage 5, teardown check: materials room and the cord; the bar is {SHARE_BAR[2]}'),
        bd.figure_row(f'minutes to swap the slowest part that wears ({slowest[1]}), with the bond test after', slowest[0], SWAP_BAR[0], 'min', 'at most',
                      mark='?', source=f'stage 5, teardown check: the step table; {SWAP_BAR[2]}'),
        bd.figure_row('fasteners that can\'t be used again', sum(s['breaks'] for s in plan['steps']), 0, 'pieces', 'at most', mark='E', source='stage 5, teardown check'),
        bd.figure_row('tools that a workshop doesn\'t have', len(special), 0, 'tools', 'at most', mark='E',
                      source=f'stage 5, teardown check: {", ".join(plan["tools"])}'),
        bd.figure_row('joints to break to free the board, other than its four wires', 0, 0, 'joints', 'at most', mark='E',
                      source=f'stage 5, teardown check: the board is out after {board_min:.1f} min, five of them the wait'),
        bd.figure_row('joints to break to reach C1 to C4, other than their own leads', sum(s['breaks'] for s in plan['steps'][:caps_at]), 0, 'joints', 'at most', mark='E',
                      source=f'stage 5, teardown check: C1 to C4 are out after {caps_min:.1f} min'),
        bd.figure_row('mass out of the teardown against what stage 2 bought for one unit, as a share', abs(bal['gap']), 0.05, 'share', 'at most', mark='E', source=bal['note']),
    ]
    r = grades['reference']
    verdict = 'pass' if all(f['holds'] for f in figures) and r['right'] == r['faulty'] and r['false_alarms'] == 0 else 'fail'
    return common.summary(ctx, STAGE, verdict, round(r['score'], 4), ['predict', 'teardown', 'world', 'grade'],
                          grades={k: {kk: v[kk] for kk in ('score', 'catch', 'craft', 'right', 'faulty', 'false_alarms', 'sound')} | ({'usd': v['usd'], 'earlier_prompt': v['earlier_prompt']} if 'usd' in v else {})
                                  for k, v in grades.items()},
                          predictions=registered, coverage=common.coverage(rows), steps=plan['steps'], tools=plan['tools'], recovery=curve,
                          streams={k: round(v, 1) for k, v in streams.items()}, critical={k: {m: round(g, 3) for m, g in v.items()} for k, v in crit.items()},
                          swaps=swap, balance=bal, pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s05-designs.json'}, figures=figures,
                          says=f"The teardown: {len(plan['steps'])} steps, {plan['minutes']:.1f} min with the five-minute wait, {curve[-1]['share']:.1%} of {total:.0f} g "
                               f"out clean to a named stream. A part that wears is swapped in {min(v['minutes'] for v in swap.values()):.0f} to {slowest[0]:.0f} min.")


SYSTEM = 'You plan the teardown and recycling of electronics and judge designs for repair and recycling. Answer with one JSON object and nothing else.'

if __name__ == '__main__':
    bd.main(STAGE, prompt_of, SYSTEM)
