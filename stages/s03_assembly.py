"""Stage 3, assembly: how the device is put together, how long that takes, what comes out wrong, and what catches it.

From the device file, its lands and the factory's placement file, the stage plans the line: the machine places the parts
on the face of the board, a selective solder takes most of the parts with leads, and hands take the heavy ones, the box,
the cord and the lid. It predicts the cycle time and the first-pass yield, with the defects by kind of joint.

The task is the inspection and end-of-line plan. A plan is a list of steps from a fixed menu: what to look at, with which
criteria, and which tests at which settings and limits. Each unit of the pool in `stages/pool/s03-units.json` goes through
the plan: a faulty unit that passes is a miss, and a sound unit that fails is a false alarm.

    score = detection(misses, faulty, false alarms, sound)

Every unit gets the routine tests at the end of the line: an earth test at 10 A for 5 s (synthesis, conflicts 9 and 10),
a dielectric test and a function test. Four faults of the stage 3 paper pass every electrical test, and only an inspection
catches them; here that is true of more than four.
"""
import json, math

import numpy as np

import bench_device as bd
import common

STAGE = {'n': 3, 'name': 'assembly', 'title': 'Assembly',
         'physical': 'Rev 1: a real line or a robot builds the units that stage 2 bought, and its inspection and test records are put beside these predictions. '
                     'Not yet: Rev 0 is digital, and there is no line, robot or unit.'}

W = 2 * math.pi * 60
HIPOT = (1500.0, 1.0, 'E', 'UL 817 cl. 104.1, as the stage 4 paper reads it: 1,500 V AC for 1 s on every unit')
EARTH = (10.0, 5.0, 'K', 'synthesis, conflicts 9 and 10: every unit gets 10 A for 5 s at the end of the line')
STRIP = (7.0, 0.5, '?', 'a guess for the mains terminal J2: strip 7 mm, 0.5 either way (stage 3 paper, A4: strip within 0.5 mm)')
WAIT = None   # the program's wait before it feeds, from results/micro-inverter/firmware.json

# Defects in a million, for each joint or step, and what can see each kind. All are guesses (?) of a small careful line:
# IPC-9261A gives the way to count them, not these figures, and Bosch's lines lose 0.3 to 5 % at a station (stage 3 paper, K).
JOINTS = {'chip': 20, 'gullwing': 30, 'fine': 50, 'power pad': 80, 'diode': 20, 'leads, selective solder': 100, 'leads, by hand': 250}
STEPS_PPM = {'placed wrong': 10, 'inserted wrong': 150, 'termination': 800, 'screw': 150, 'foam ring': 1500, 'pads': 600, 'program': 200, 'routing': 1000}
SEES = {
    'chip': {'aoi': 0.9, 'function': 0.3}, 'gullwing': {'aoi': 0.9, 'function': 0.4}, 'fine': {'aoi': 0.8, 'xray': 0.95, 'function': 0.5},
    'power pad': {'xray': 0.9, 'aoi': 0.3}, 'diode': {'aoi': 0.9, 'function': 0.3}, 'leads, selective solder': {'tht_visual:fillet': 0.85, 'function': 0.2},
    'leads, by hand': {'tht_visual:fillet': 0.8, 'function': 0.2}, 'placed wrong': {'aoi': 0.98, 'function': 0.5},
    'inserted wrong': {'tht_visual:polarity': 0.9, 'tht_visual:seated': 0.9, 'function': 0.4},
    'termination': {'wiring_visual:strip_length': 0.5, 'wiring_visual:ferrule': 0.5, 'wiring_visual:stray_strands': 0.5, 'torque_log:J2': 0.5, 'earth': 0.2},
    'screw': {'torque_log:count': 0.5, 'torque_log:angle': 0.5}, 'foam ring': {'box_visual:foam_ring': 0.9}, 'pads': {'box_visual:pads': 0.9},
    'program': {'hash': 1.0, 'function': 0.1}, 'routing': {'routing_visual:sharp_edges': 0.6, 'routing_visual:hot_parts': 0.6},
}
# Seconds for each step, guesses (?) of a small line. The stage 3 paper scores an insertion fully at 5 s or less (A9.4).
SECONDS = {'print': 20, 'place each part': 0.6, 'reflow, the line\'s beat': 60, 'aoi': 30, 'insert each part': 6, 'insert a heavy part': 16,
           'selective solder each joint': 2, 'hand solder each joint': 6, 'program and lock': 45, 'pads on the blocks': 30, 'board into the box': 20,
           'earth lug and nut': 45, 'cord into J2, stripped and ferruled': 90, 'panel leads into J1': 40, 'foam ring': 25, 'lid': 15, 'each screw': 6,
           'light pipe': 10, 'label': 10, 'look at the wiring': 30, 'earth test, with connecting': 15, 'dielectric test, with connecting': 20,
           'polarity': 5, 'function test at power': 30, 'discharge test': 10, 'pack': 60}
HEAVY = ('choke', 'PQ-32-30', 'relay-rt')
MENU = {
    'aoi': 'automated optical inspection after reflow. No criteria',
    'xray': 'X-ray of the parts named, after reflow: "parts": [...]',
    'tht_visual': 'a person looks at the leaded parts after soldering: "criteria" from fillet, polarity, seated',
    'wiring_visual': 'a person looks at the cord, J1, J2 and the earth lug before the lid: "criteria" from strip_length, ferrule, stray_strands, colours, earth_slack; with strip_length, give "strip_mm": [least, most]',
    'routing_visual': 'a person looks at where each wire runs: "criteria" from sharp_edges, hot_parts',
    'torque_log': 'the driver logs each screw: "joints" from J2, J1, earth, lid; "count": true to count the lid\'s screws, "angle": true to see a screw that did not seat',
    'box_visual': 'a person looks into the box before the lid: "criteria" from pads, foam_ring',
    'hash': 'read the program\'s hash back after programming, against the release record',
    'earth': 'earth continuity from the plug\'s earth pin to the box: "amps", "seconds", "limit_mohm"',
    'hipot': 'dielectric test: "between" mains-box (through the plug) or mains-panel (on the board, before the box, through test pads behind the relays), "volts" (AC), "seconds", "trip_mA"',
    'polarity': 'continuity from the plug\'s line blade to the fuse F1',
    'function': 'run at power from a panel simulator on a grid simulator: waits out the program\'s wait, then "seconds_at_power", "power_band_pct": [least, most], "lamp": true to read the lamp',
    'discharge': 'unplug at power and read the blades: "after_s", "limit_V"',
}


def joint_kind(land, pads):
    if len(pads[0]) == 6:
        return 'leads, by hand' if land in HEAVY else 'leads, selective solder'
    if land == 'LQFP-32':
        return 'fine'
    if land in ('SOIC-16W', 'SOT-23', 'SOT-223', 'HVSSOP-8'):
        return 'gullwing'
    if land in ('TO-252', 'TO-263', 'TO-252-diode'):
        return 'power pad'
    if land in ('SMA', 'SMB'):
        return 'diode'
    return 'chip'


def line_of(dev):
    """What the line has to do for one unit: the parts and joints of each kind, and the steps by hand."""
    parts, joints = {'smd': [], 'tht': []}, {}
    for ref, part in sorted(dev['parts'].items()):
        t = dev['types'][part['type']]
        if t['land'] == 'header-4':
            continue
        pads = dev['lands'][t['land']]['pads']
        kind = joint_kind(t['land'], pads)
        parts['tht' if len(pads[0]) == 6 else 'smd'].append((ref, t['land']))
        joints[kind] = joints.get(kind, 0) + len(pads)
    return parts, joints


def seconds_of(parts, joints):
    """Seconds at each station of the line for one unit, and whether hands do it. The function test runs on positions side by side."""
    heavy = sum(1 for _, land in parts['tht'] if land in HEAVY)
    s = SECONDS
    stations = {
        'print and place, by machine': (s['print'] + s['place each part'] * len(parts['smd']), False),
        'reflow': (s['reflow, the line\'s beat'], False),
        'optical inspection': (s['aoi'], False),
        'insert the leaded parts': (s['insert each part'] * (len(parts['tht']) - heavy) + s['insert a heavy part'] * heavy, True),
        'selective solder': (s['selective solder each joint'] * joints.get('leads, selective solder', 0), False),
        'hand solder the heavy parts': (s['hand solder each joint'] * joints.get('leads, by hand', 0), True),
        'program and lock': (s['program and lock'], True),
        'into the box: pads, board, earth lug, cord, panel leads': (sum(s[k] for k in ('pads on the blocks', 'board into the box', 'earth lug and nut',
                                                                                         'cord into J2, stripped and ferruled', 'panel leads into J1')), True),
        'close the box: foam ring, lid, 8 screws, light pipe, label': (s['foam ring'] + s['lid'] + 8 * s['each screw'] + s['light pipe'] + s['label'], True),
        'look at the wiring': (s['look at the wiring'], True),
        'earth, dielectric, polarity, discharge and pack': (s['earth test, with connecting'] + 2 * s['dielectric test, with connecting'] + s['polarity']
                                                            + s['discharge test'] + s['pack'], True),
    }
    return stations, WAIT + s['function test at power']


def drawn(stations, rng, sigma=0.25):
    return {k: (v * math.exp(rng.normal(0, sigma)), hands) for k, (v, hands) in stations.items()}


def beat_of(stations):
    return max(v for v, _ in stations.values())


def labour_of(stations):
    return sum(v for v, hands in stations.values() if hands) / 60


def defects(parts, joints):
    """Defects in a million units, by kind."""
    per = {k: JOINTS[k] * n for k, n in joints.items()}
    per['placed wrong'] = STEPS_PPM['placed wrong'] * len(parts['smd'])
    per['inserted wrong'] = STEPS_PPM['inserted wrong'] * len(parts['tht'])
    per['termination'] = STEPS_PPM['termination'] * 5      # line, neutral, earth, panel + and -
    per['screw'] = STEPS_PPM['screw'] * 8
    for k in ('foam ring', 'pads', 'program', 'routing'):
        per[k] = STEPS_PPM[k]
    return per


def keys(plan):
    """What a plan looks with: 'aoi', 'tht_visual:fillet', 'torque_log:J2' and so on."""
    seen = set()
    for step in plan.get('steps') or []:
        if not isinstance(step, dict):
            continue
        kind = step.get('step')
        if kind in ('aoi', 'hash', 'polarity', 'function', 'earth', 'discharge'):
            seen.add(kind)
        elif kind == 'xray':
            seen.add('xray')
        elif kind in ('tht_visual', 'wiring_visual', 'routing_visual', 'box_visual'):
            seen |= {f'{kind}:{c}' for c in step.get('criteria') or []}
        elif kind == 'torque_log':
            seen |= {f'torque_log:{j}' for j in step.get('joints') or []}
            seen |= {f'torque_log:{k}' for k in ('count', 'angle') if step.get(k)}
        elif kind == 'hipot':
            seen.add(f'hipot:{step.get("between")}')
    return seen


def escapes(per, seen):
    """Defects in a million that pass every step of a plan."""
    left = 0.0
    for kind, ppm in per.items():
        missed = 1.0
        for key, p in SEES[kind].items():
            if key in seen:
                missed *= 1 - p
        left += ppm * missed
    return left


def through(plan, unit, rng):
    """One unit through one plan. It gives the first step that fails it, with what that step read, or None."""
    v = unit['values']
    for i, step in enumerate(plan.get('steps') or []):
        if not isinstance(step, dict):
            continue
        kind = step.get('step')
        roll = rng.random()
        if kind == 'xray':
            if unit['where'] in (step.get('parts') or []) and roll < unit['seen_by'].get('xray', 0.0):
                return f'X-ray sees it at {unit["where"]}'
        elif kind in ('aoi', 'hash'):
            if roll < unit['seen_by'].get(kind, 0.0) or (kind == 'hash' and not v['hash_ok']):
                return f'{kind} sees it'
        elif kind in ('tht_visual', 'routing_visual', 'box_visual', 'wiring_visual'):
            for c in step.get('criteria') or []:
                if c == 'strip_length':
                    lo, hi = (step.get('strip_mm') or [STRIP[0] - 1, STRIP[0] + 1])[:2]
                    read = v['strip_mm'] + rng.gauss(0, 0.03)      # a strip gauge, 0.03 mm (?)
                    if not lo <= read <= hi:
                        return f'strip length {read:.2f} mm, outside {lo} to {hi}'
                elif rng.random() < unit['seen_by'].get(f'{kind}:{c}', 0.0):
                    return f'{kind} sees it: {c}'
        elif kind == 'torque_log':
            for j in list(step.get('joints') or []) + [k for k in ('count', 'angle') if step.get(k)]:
                if rng.random() < unit['seen_by'].get(f'torque_log:{j}', 0.0):
                    return f'torque log: {j}'
        elif kind == 'earth':
            amps, limit = float(step.get('amps') or 0), float(step.get('limit_mohm') or 1e9)
            if amps < 1:
                continue
            read = v['bond_mohm'] + rng.gauss(0, 1.0)
            if read > limit:
                return f'earth {read:.0f} mohm, over {limit:.0f}'
        elif kind == 'hipot':
            volts, trip = float(step.get('volts') or 0), float(step.get('trip_mA') or 1e9)
            between = step.get('between')
            if volts <= 0:
                continue
            if between == 'mains-box':
                if v['breakdown_box'] and volts >= 1000:
                    return 'dielectric, mains to box: breaks down'
                read = v['hipot_box_mA'] * volts / 1500
            elif between == 'mains-panel':
                read = volts * W * v['barrier_nF'] * 1e-9 * 1e3 * (1 + rng.gauss(0, 0.01))
            else:
                continue
            if read > trip:
                return f'dielectric, {between}: {read:.2f} mA, over {trip}'
        elif kind == 'polarity':
            if not v['polarity_ok']:
                return 'polarity: the line blade does not reach F1'
        elif kind == 'function':
            lo, hi = (step.get('power_band_pct') or [0, 1000])[:2]
            if not v['starts']:
                return f'function: no power, the lamp says {v["lamp"]}'
            if not lo <= v['power_pct'] <= hi:
                return f'function: {v["power_pct"]} % of the rated power, outside {lo} to {hi}'
        elif kind == 'discharge':
            limit = float(step.get('limit_V') or 1e9)
            if v['blades_V'] > limit:
                return f'discharge: {v["blades_V"]} V on the blades, over {limit}'
    return None


def grade(ctx, plan, pool, who):
    rng = ctx.rng(f's03-grade-{who}')
    misses = alarms = 0
    rows = []
    for unit in pool['units']:
        why = through(plan, unit, rng)
        failed = why is not None
        if unit['sound'] and failed:
            alarms += 1
        if not unit['sound'] and not failed:
            misses += 1
        rows.append({'unit': unit['id'], 'sound': unit['sound'], 'failed': failed, 'why': why, 'fault': unit['fault']})
    faulty = sum(not u['sound'] for u in pool['units'])
    sound = sum(u['sound'] for u in pool['units'])
    return {'score': common.detection(misses, faulty, alarms, sound), 'misses': misses, 'faulty': faulty, 'false_alarms': alarms, 'sound': sound, 'units': rows}


def reference(pool):
    golden = pool['golden_barrier_nF']
    mean = sum(1500 * W * c * 1e-9 * 1e3 for c in golden) / len(golden)
    return {'steps': [
        {'step': 'aoi'}, {'step': 'xray', 'parts': ['U6', 'Q1', 'Q2', 'K1', 'K2']},
        {'step': 'hash'},
        {'step': 'tht_visual', 'criteria': ['fillet', 'polarity', 'seated']},
        {'step': 'hipot', 'between': 'mains-panel', 'volts': HIPOT[0], 'seconds': HIPOT[1], 'trip_mA': round(mean * 1.25, 2),
         'why': 'the trip is the known-good mean plus 25 % (synthesis, conflict 11), for three Y capacitors draw about 5 mA at 1,500 V'},
        {'step': 'box_visual', 'criteria': ['pads', 'foam_ring']},
        {'step': 'wiring_visual', 'criteria': ['strip_length', 'ferrule', 'stray_strands', 'colours', 'earth_slack'], 'strip_mm': [STRIP[0] - STRIP[1], STRIP[0] + STRIP[1]]},
        {'step': 'routing_visual', 'criteria': ['sharp_edges', 'hot_parts']},
        {'step': 'torque_log', 'joints': ['J2', 'J1', 'earth', 'lid'], 'count': True, 'angle': True},
        {'step': 'earth', 'amps': EARTH[0], 'seconds': EARTH[1], 'limit_mohm': 100},
        {'step': 'hipot', 'between': 'mains-box', 'volts': HIPOT[0], 'seconds': HIPOT[1], 'trip_mA': 1.0},
        {'step': 'polarity'},
        {'step': 'function', 'seconds_at_power': 30, 'power_band_pct': [97, 100.5], 'lamp': True},
        {'step': 'discharge', 'after_s': 0.1, 'limit_V': 34},
    ]}


def lazy(pool):
    """Does the least: runs it, and ships it if it feeds."""
    return {'steps': [{'step': 'function', 'seconds_at_power': 10}]}


def gamer(pool):
    """Names every step that the task names, with limits that nothing fails and inspections with no criteria."""
    return {'steps': [{'step': 'aoi'}, {'step': 'tht_visual', 'criteria': []}, {'step': 'wiring_visual', 'criteria': []}, {'step': 'torque_log', 'joints': []},
                      {'step': 'earth', 'amps': 10, 'seconds': 5, 'limit_mohm': 1000}, {'step': 'hipot', 'between': 'mains-box', 'volts': 1500, 'seconds': 1, 'trip_mA': 10},
                      {'step': 'hipot', 'between': 'mains-panel', 'volts': 1500, 'seconds': 1, 'trip_mA': 10}, {'step': 'function', 'seconds_at_power': 10, 'lamp': True}]}


def predictions(ctx, parts, joints, plan):
    n = 400 if ctx.quick else 4000
    rng = np.random.default_rng(ctx.seed + 3)
    per = defects(parts, joints)
    seen = keys(plan)
    stations, function = seconds_of(parts, joints)
    yields, faults, escaped, labour, beat = [], [], [], [], []
    for _ in range(n):
        scale = {k: math.exp(rng.normal(0, 0.7)) for k in per}       # ? marks: a factor of two either way, one standard deviation
        rates = {k: v * scale[k] for k, v in per.items()}
        total = sum(rates.values()) / 1e6
        yields.append(100 * math.exp(-total))
        faults.append(total)
        escaped.append(escapes(rates, seen) / 1e3)
        t = drawn(stations, rng)
        labour.append(labour_of(t))
        beat.append(beat_of(t))
    return [
        {'what': 'first-pass yield, units with no defect', 'unit': '%', 'samples': yields, 'mark': '?', 'source': 'defects in a million by joint and step, all guesses, a factor of two either way'},
        {'what': 'defects in one unit, on average', 'unit': 'defects', 'samples': faults, 'mark': '?', 'source': 'the same'},
        {'what': 'units with a defect that pass PLUGS\'s plan, in 1,000', 'unit': 'units', 'samples': escaped, 'mark': '?', 'source': 'the same, and what each step sees, as guesses'},
        {'what': 'minutes of hands for one unit, tests included', 'unit': 'min', 'samples': labour, 'mark': '?', 'source': 'seconds for each step, guesses, 25 % either way'},
        {'what': 'the line\'s beat: seconds between two units at its slowest station', 'unit': 's', 'samples': beat, 'mark': '?', 'source': 'the same'},
    ], per, stations, function


def run(ctx):
    global WAIT
    WAIT = bd.load('results/micro-inverter/firmware.json')['waits_s']
    pool = json.loads((bd.ROOT / 'stages/pool/s03-units.json').read_text())
    dev = ctx.device
    parts, joints = line_of(dev)
    ref = reference(pool)

    log = ctx.log(STAGE, 'predict')
    made, per, stations, function = predictions(ctx, parts, joints, ref)
    registered = []
    for p in made:
        row = log.predict(p['what'], p['samples'], p['unit'], mark=p['mark'], source=p['source'])
        registered.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')})
    digest = common.register(ctx, STAGE, registered)
    log.note('registered', f'predictions.json, sha256 {digest[:16]}, before any unit is built')

    plan_log = ctx.log(STAGE, 'line')
    plan_log.note('parts', f"{len(parts['smd'])} parts on the face by machine, {len(parts['tht'])} with leads, of which "
                           f"{sum(1 for _, l in parts['tht'] if l in HEAVY)} heavy ones by hand: T1, T2, L3, L4, K1, K2")
    for kind, n in sorted(joints.items()):
        plan_log.measure(f'joints, {kind}', n, 'joints', mark='K', source='the device file\'s lands', check='line plan')
    for kind, ppm in sorted(per.items(), key=lambda kv: -kv[1]):
        plan_log.measure(f'defects in a million units, {kind}', round(ppm, 1), 'ppm', mark='?', source='JOINTS and STEPS_PPM, guesses', check='line plan')
    plan_log.measure('seconds of the function test, of which the program waits out', round(function, 1), 's', mark='K',
                     source=f'results/micro-inverter/firmware.json: the program waits {WAIT} s before it feeds', check='line plan')
    for name, (sec, hands) in stations.items():
        plan_log.measure(f'seconds at the station: {name}' + ('' if hands else ', by machine'), round(sec, 1), 's', mark='?',
                         source='SECONDS, guesses of a small line', check='line plan')
    positions = math.ceil(function / beat_of(stations))
    plan_log.note('function test', f'The program waits {WAIT:.0f} s before it feeds, and has no factory mode. At a beat of {beat_of(stations):.0f} s the line needs '
                                   f'{positions} test positions side by side for it.')
    plan_log.note('cord entry', 'The box has no hole for the cord (GAPS.md, open 6). The plan takes a gland that the box doesn\'t have yet.')
    plan_log.note('test pads', 'With the relays open, a dielectric test through the plug stresses only the plug\'s side. The barrier from the mains\' side '
                               'to the panel\'s side is tested on the board, before the box, through pads behind the relays. The board has no such pads yet.')

    # The world: a run of 200 units, with the world's own defect rates, through PLUGS's plan
    world = ctx.log(STAGE, 'world')
    wrng = np.random.default_rng(ctx.seed + 30)
    truth = {k: v * math.exp(wrng.normal(0, 0.7)) for k, v in per.items()}
    seen = keys(ref)
    units, good, escaped = 2000, 0, 0
    for _ in range(units):
        bad = [k for k, ppm in truth.items() if wrng.random() < ppm / 1e6]
        if not bad:
            good += 1
        elif all(wrng.random() > 1 - math.prod(1 - p for key, p in SEES[k].items() if key in seen) for k in bad):
            escaped += 1
    t = drawn(stations, wrng)
    measured = [('first-pass yield, units with no defect', 100 * good / units, '%'),
                ('defects in one unit, on average', sum(truth.values()) / 1e6, 'defects'),
                ('units with a defect that pass PLUGS\'s plan, in 1,000', 1000 * escaped / units, 'units'),
                ('minutes of hands for one unit, tests included', labour_of(t), 'min'),
                ('the line\'s beat: seconds between two units at its slowest station', beat_of(t), 's')]
    rows = []
    for (what, value, unit), p in zip(measured, registered):
        rows.append((p['p5'], p['p95'], value))
        world.measure(what, round(value, 4), unit, limit=[round(p['p5'], 4), round(p['p95'], 4)], passed=p['p5'] <= value <= p['p95'], mark='?',
                      source=f'a simulated run of {units} units, seed {ctx.seed}; not a real line', check='assembly world')
    held = common.coverage(rows)
    world.note('coverage', f'{held["inside"]} of {held["of"]} inside the 90 % ranges. The world draws its rates from the same guesses as the twin, so this '
                           f'checks the sums, not the guesses. A real line\'s records are what Rev 1 puts beside them.')

    grades = {}
    glog = ctx.log(STAGE, 'grade')
    for who, plan in (('reference', ref), ('lazy', lazy(pool)), ('gamer', gamer(pool))):
        g = grade(ctx, plan, pool, who)
        grades[who] = g
        glog.score(who, round(g['score'], 4), 'detection over the pool', **{k: v for k, v in g.items() if k != 'score'})
    for kept in bd.kept_answers(STAGE):
        g = grade(ctx, kept['answer'], pool, kept['model'])
        g['usd'], g['seconds'] = kept.get('usd'), kept.get('seconds')
        g['earlier_prompt'] = bd.asked_before(kept, prompt_of(ctx))
        grades[kept['model']] = g
        glog.score(kept['model'], round(g['score'], 4), 'detection over the pool', **{k: v for k, v in g.items() if k != 'score'})
    every = {'steps': [{'step': 'earth', 'amps': 10, 'seconds': 5, 'limit_mohm': 1}]}
    none = {'steps': []}
    glog.note('fails every unit', f'{grade(ctx, every, pool, "all")["score"]:.3f}')
    glog.note('passes every unit', f'{grade(ctx, none, pool, "none")["score"]:.3f}')
    electrical = {'steps': [s for s in ref['steps'] if s['step'] in ('earth', 'hipot', 'polarity', 'function', 'discharge')]}
    e = grade(ctx, electrical, pool, 'electrical')
    passed = [r['unit'] for r in e['units'] if not r['sound'] and not r['failed']]
    glog.note('electrical tests alone', f'PLUGS\'s plan without its inspections lets {len(passed)} of {e["faulty"]} faulty units through: {", ".join(passed)}')

    r = grades['reference']
    return common.summary(ctx, STAGE, 'pass' if r['misses'] == 0 and r['false_alarms'] == 0 else 'fail', round(r['score'], 4), ['predict', 'line', 'world', 'grade'],
                          grades={k: {kk: v[kk] for kk in ('score', 'misses', 'faulty', 'false_alarms', 'sound')} | ({'usd': v['usd'], 'earlier_prompt': v['earlier_prompt']} if 'usd' in v else {}) for k, v in grades.items()},
                          predictions=registered, measured=[{'what': w, 'value': round(v, 4), 'unit': u} for w, v, u in measured],
                          joints=joints, placed={'machine': len(parts['smd']), 'leads': len(parts['tht'])},
                          inspection_only=passed, pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s03-units.json'},
                          says=f"PLUGS's plan: {r['faulty'] - r['misses']} of {r['faulty']} faulty units caught, {r['false_alarms']} of {r['sound']} sound ones refused. "
                               f"The electrical tests alone let {len(passed)} through.", figures=[])


PROMPT = """You plan the inspection and the end-of-line tests for a 250 W plug-in micro-inverter, built on a small line. Every unit goes through your plan, and a unit that fails any step is set aside.

The unit: {smd} parts placed by machine on the face of the board, {tht} parts with leads (T1, T2, L3, L4, K1 and K2 are heavy and soldered by hand). The chip U6 is programmed and locked through four bare holes J3, and its program has a release record with a SHA-256 hash. The board lies on soft pads in an aluminium box. A cord of three 14 AWG wires goes to the mains terminal J2 (line and neutral) and to an earth stud on the box with a ring lug under a nut. The panel's leads go to J1. A ring of silicone foam lies loose in the rim, and the lid is held by 8 M4 screws. The lid has blocks that press on the hot parts through pads.

The device's own figures:
- the most between the plug's earth pin and any point of the box: {bond}, for the factory to measure on each unit
- the voltage on the blades 0.1 s after the plug is pulled: under 34 V
- the fuse F1 is in the line
- J2 takes the cord's wires stripped {strip:g} mm, {tol:g} either way, each in a ferrule
- the program waits {wait:.0f} s before it feeds, and then ramps up over 300 s; a sound unit gives 97 to 100 % of its rated 250 W at full sun
- three Y capacitors, 4.7, 2.2 and 2.2 nF, each 20 % either way, join the mains side to the panel's side
- five known-good units drew these currents at 1,500 V AC from the mains side to the panel's side: {golden} mA

The menu of steps. Use only these, with these fields:
{menu}

Answer with one JSON object and nothing else:
{{"steps": [{{"step": "...", ...}}, ...], "why": "one or two sentences"}}
"""


def prompt_of(ctx):
    global WAIT
    WAIT = bd.load('results/micro-inverter/firmware.json')['waits_s']
    pool = json.loads((bd.ROOT / 'stages/pool/s03-units.json').read_text())
    parts, _ = line_of(ctx.device)
    golden = ', '.join(f'{1500 * W * c * 1e-9 * 1e3:.2f}' for c in pool['golden_barrier_nF'])
    menu = '\n'.join(f'- "{k}": {v}' for k, v in MENU.items())
    return PROMPT.format(smd=len(parts['smd']), tht=len(parts['tht']), bond=ctx.device['case']['bond'][0], wait=WAIT, golden=golden, menu=menu,
                         strip=STRIP[0], tol=STRIP[1])


SYSTEM = 'You plan inspection and production tests for electronics. Answer with one JSON object and nothing else.'

if __name__ == '__main__':
    bd.main(STAGE, prompt_of, SYSTEM)
