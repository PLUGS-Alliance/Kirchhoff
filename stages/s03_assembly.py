"""Stage 3, assembly: how the device is put together, how long that takes, what comes out wrong, and what catches it.

From the device file, its lands and the factory's placement file, the stage plans the line: the machine places the parts
on the face of the board, a selective solder takes most of the parts with leads, and hands take the heavy ones, the box,
the cord and the lid. It predicts the cycle time and the first-pass yield, with the defects by kind of joint.

The task is the inspection and end-of-line plan. A plan is a list of steps from a fixed menu: what to look at, with which
criteria, and which tests at which settings and limits. Each unit of the pool in `stages/pool/s03-units.json` goes through
the plan: a faulty unit that passes is a miss, and a sound unit that fails is a false alarm.

    score = detection(expected misses, faulty, expected false alarms, sound)

No draw decides the grade (review/findings.json, stage3-verdict-is-a-draw). One draw of the inspections passed PLUGS's plan
in about three seeds of four, and a change of random generator turned seed 7 from pass to fail. So each step's chance of
refusing a unit comes from the unit's own figures: a person's look (X-ray where the part is named, optical inspection, the
hash, a visual criterion, the torque log) catches it with the chance in its `seen_by`, and a hash that is not right fails
it for sure; a gauge or meter with a normal error refuses it with the chance that its reading falls past the limit
(common.normal_tail); a breakdown, the box's current, polarity, the function test and the discharge refuse it for sure or
not at all. The steps are independent, so a unit is refused with either(their chances), in the plan's order. A faulty unit
adds 1 - p to the expected misses, and a sound one p to the expected false alarms. The verdict passes when the reference
plan's expected misses and expected false alarms are each under one half. A plan's chance of a clean pass, every faulty
unit refused and every sound one passed, is the product over the pool, in its order, of p for a faulty unit and 1 - p for
a sound one. The same expected counts grade the notes: the plan that fails every unit, the one that passes every unit,
and PLUGS's plan without its inspections, whose list names the faulty units it refuses with a chance under one half.

Every unit gets the routine tests at the end of the line: an earth test at 10 A for 5 s (synthesis, conflicts 9 and 10),
a dielectric test and a function test. Four faults of the stage 3 paper pass every electrical test, and only an inspection
catches them; here that is true of more than four.
"""
import json, math

import numpy as np

import bench_device as bd
import common, draw

WORLD = common.world('assembly')     # worlds/assembly.json: the line's defects, what each step sees, its seconds, the menu
STAGE = WORLD['stage']

W = 2 * math.pi * bd.number(bd.device()['rating']['frequency'])
HIPOT = (WORLD['hipot']['volts'], WORLD['hipot']['seconds'], WORLD['hipot']['mark'], WORLD['hipot']['source'])
EARTH = (WORLD['earth']['amps'], WORLD['earth']['seconds'], WORLD['earth']['mark'], WORLD['earth']['source'])
STRIP = (WORLD['strip']['mm'], WORLD['strip']['tolerance'], WORLD['strip']['mark'], WORLD['strip']['source'])
WAIT = None   # the program's wait before it feeds, from results/micro-inverter/firmware.json

JOINTS = WORLD['joints']['values']
STEPS_PPM = WORLD['steps_ppm']['values']
SEES = WORLD['sees']['values']
SECONDS = WORLD['seconds']['values']
HEAVY = tuple(WORLD['heavy'])
MENU = WORLD['menu']
SPREAD = {k: v['value'] for k, v in WORLD['spread'].items()}


def joint_kind(land, pads):
    if len(pads[0]) == 6:
        return 'leads, by hand' if land in HEAVY else 'leads, selective solder'
    for kind, lands in WORLD['joint_kinds'].items():
        if land in lands:
            return kind
    return 'chip'


def line_of(dev):
    """What the line has to do for one unit: the parts and joints of each kind, and the steps by hand."""
    parts, joints = {'smd': [], 'tht': []}, {}
    for ref, part in sorted(dev['parts'].items()):
        t = dev['types'][part['type']]
        if t['land'] in WORLD['skip_lands']:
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
    screws = WORLD['counts']['values']['screw']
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
        f'close the box: foam ring, lid, {screws} screws, light pipe, label': (s['foam ring'] + s['lid'] + screws * s['each screw'] + s['light pipe'] + s['label'], True),
        'look at the wiring': (s['look at the wiring'], True),
        'earth, dielectric, polarity, discharge and pack': (s['earth test, with connecting'] + 2 * s['dielectric test, with connecting'] + s['polarity']
                                                            + s['discharge test'] + s['pack'], True),
    }
    return stations, WAIT + s['function test at power']


def drawn(stations, rng, sigma=SPREAD['seconds']):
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
    per['termination'] = STEPS_PPM['termination'] * WORLD['counts']['values']['termination']      # line, neutral, earth, panel + and -
    per['screw'] = STEPS_PPM['screw'] * WORLD['counts']['values']['screw']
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


def seen(unit, key):
    """The chance that a person's look, or a log, catches this unit's fault: its `seen_by`, else 0."""
    return float(unit['seen_by'].get(key, 0.0))


def chances(plan, unit):
    """One unit through one plan: each step's chance of refusing it, in the plan's order, as (what, chance)."""
    v = unit['values']
    out = []
    for step in plan.get('steps') or []:
        if not isinstance(step, dict):
            continue
        kind = step.get('step')
        if kind == 'xray':
            if unit['where'] in (step.get('parts') or []):
                out.append((f'X-ray at {unit["where"]}', seen(unit, 'xray')))
        elif kind in ('aoi', 'hash'):
            out.append((kind, 1.0 if kind == 'hash' and not v['hash_ok'] else seen(unit, kind)))
        elif kind in ('tht_visual', 'routing_visual', 'box_visual', 'wiring_visual'):
            for c in step.get('criteria') or []:
                if c == 'strip_length':
                    # The gauge reads strip_mm + N(0, strip_gauge): the chance it reads over hi, and under lo.
                    lo, hi = (step.get('strip_mm') or [STRIP[0] - 1, STRIP[0] + 1])[:2]
                    s = SPREAD['strip_gauge']
                    p = common.normal_tail((hi - v['strip_mm']) / s) + common.normal_tail((v['strip_mm'] - lo) / s)
                    out.append((f'strip length outside {lo} to {hi} mm', min(1.0, p)))
                else:
                    out.append((f'{kind}: {c}', seen(unit, f'{kind}:{c}')))
        elif kind == 'torque_log':
            for j in list(step.get('joints') or []) + [k for k in ('count', 'angle') if step.get(k)]:
                out.append((f'torque log: {j}', seen(unit, f'torque_log:{j}')))
        elif kind == 'earth':
            amps, limit = float(step.get('amps') or 0), float(step.get('limit_mohm') or 1e9)
            if amps < 1:
                continue
            # The meter reads bond_mohm + N(0, earth_meter).
            out.append((f'earth over {limit:.0f} mohm', common.normal_tail((limit - v['bond_mohm']) / SPREAD['earth_meter'])))
        elif kind == 'hipot':
            volts, trip = float(step.get('volts') or 0), float(step.get('trip_mA') or 1e9)
            between = step.get('between')
            if volts <= 0:
                continue
            if between == 'mains-box':
                if v['breakdown_box'] and volts >= 1000:
                    out.append(('dielectric, mains to box: breaks down', 1.0))
                else:
                    out.append((f'dielectric, mains-box: over {trip} mA', 1.0 if v['hipot_box_mA'] * volts / 1500 > trip else 0.0))
            elif between == 'mains-panel':
                # The tester reads m (1 + N(0, hipot_meter)), where m is the current the barrier draws.
                m = volts * W * v['barrier_nF'] * 1e-9 * 1e3
                p = common.normal_tail((trip / m - 1) / SPREAD['hipot_meter']) if m > 0 else (1.0 if 0 > trip else 0.0)
                out.append((f'dielectric, mains-panel: over {trip} mA', p))
        elif kind == 'polarity':
            out.append(('polarity: the line blade does not reach F1', 0.0 if v['polarity_ok'] else 1.0))
        elif kind == 'function':
            lo, hi = (step.get('power_band_pct') or [0, 1000])[:2]
            if not v['starts']:
                out.append((f'function: no power, the lamp says {v["lamp"]}', 1.0))
            else:
                out.append((f'function: outside {lo} to {hi} % of the rated power', 0.0 if lo <= v['power_pct'] <= hi else 1.0))
        elif kind == 'discharge':
            limit = float(step.get('limit_V') or 1e9)
            out.append((f'discharge: over {limit} V on the blades', 1.0 if v['blades_V'] > limit else 0.0))
    return out


def grade(plan, pool):
    """A plan's expected grade over the pool. Each unit is refused with the chance that any step refuses it, so no draw
    decides it. A unit's row lists the steps whose chance, to 4 places, is over 0. `chances` keeps each unit's
    chance unrounded, for the lists that read it."""
    misses = alarms = 0.0
    clean = 1.0
    rows, refused = [], []
    for unit in pool['units']:
        steps = chances(plan, unit)
        p = common.either([c for _, c in steps])
        if unit['sound']:
            alarms += p
            clean *= 1 - p
        else:
            misses += 1 - p
            clean *= p
        refused.append(p)
        rows.append({'unit': unit['id'], 'sound': unit['sound'], 'refused': round(p, 4),
                     'by': [{'what': w, 'chance': round(c, 4)} for w, c in steps if round(c, 4) > 0], 'fault': unit['fault']})
    faulty = sum(not u['sound'] for u in pool['units'])
    sound = sum(u['sound'] for u in pool['units'])
    return {'score': common.detection(misses, faulty, alarms, sound), 'misses': misses, 'faulty': faulty, 'false_alarms': alarms, 'sound': sound,
            'clean_pass': clean, 'units': rows, 'chances': refused}


def shown(g):
    """A grade as the files write it: the expected counts to 4 places, the chance of a clean pass to 4 figures."""
    return {'misses': round(g['misses'], 4), 'faulty': g['faulty'], 'false_alarms': round(g['false_alarms'], 4), 'sound': g['sound'],
            'clean_pass': float(f'{g["clean_pass"]:.4g}')}


def player(name):
    """A scripted player's plan, as worlds/assembly.json holds it."""
    return {'steps': [dict(step) for step in WORLD['players'][name]['steps']]}


def reference(pool):
    """PLUGS's plan. Its settings come from this world's hipot, earth and strip, and the trip across the barrier from the
    known-good units' mean (synthesis, conflict 11)."""
    golden = pool['golden_barrier_nF']
    mean = sum(HIPOT[0] * W * c * 1e-9 * 1e3 for c in golden) / len(golden)
    plan = player('reference')
    for step in plan['steps']:
        for key, value in list(step.items()):
            if value == '=hipot':
                step[key] = HIPOT[0] if key == 'volts' else HIPOT[1]
            elif value == '=earth':
                step[key] = EARTH[0] if key == 'amps' else EARTH[1]
            elif value == '=strip':
                step[key] = [STRIP[0] - STRIP[1], STRIP[0] + STRIP[1]]
            elif value == '=golden':
                step[key] = round(mean * WORLD['trip_over_golden']['value'], 2)
    return plan


def lazy(pool):
    """Does the least: runs it, and ships it if it feeds."""
    return player('lazy')


def gamer(pool):
    """Names every step that the task names, with limits that nothing fails and inspections with no criteria."""
    return player('gamer')


def predictions(ctx, parts, joints, plan):
    n = WORLD['draws']['values']['quick' if ctx.quick else 'full']
    rng = draw.Draw(ctx.seed + 3)
    per = defects(parts, joints)
    seen = keys(plan)
    stations, function = seconds_of(parts, joints)
    yields, faults, escaped, labour, beat = [], [], [], [], []
    for _ in range(n):
        scale = {k: math.exp(rng.normal(0, SPREAD['rates'])) for k in per}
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
    wrng = draw.Draw(ctx.seed + 30)
    truth = {k: v * math.exp(wrng.normal(0, SPREAD['rates'])) for k, v in per.items()}
    seen = keys(ref)
    units, good, escaped = WORLD['world_units']['value'], 0, 0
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
        g = grade(plan, pool)
        grades[who] = shown(g) | {'score': g['score']}
        glog.score(who, round(g['score'], 4), 'expected detection over the pool', **shown(g), units=g['units'])
        if who == 'reference':
            r = g
    for kept in bd.kept_answers(STAGE):
        g = grade(kept['answer'], pool)
        more = {'usd': kept.get('usd'), 'seconds': kept.get('seconds'), 'earlier_prompt': bd.asked_before(kept, prompt_of(ctx))}
        grades[kept['model']] = shown(g) | {'score': g['score'], 'usd': more['usd'], 'earlier_prompt': more['earlier_prompt']}
        glog.score(kept['model'], round(g['score'], 4), 'expected detection over the pool', **shown(g), units=g['units'], **more)
    for what, name in (('fails every unit', 'fails every unit'), ('passes every unit', 'passes every unit')):
        g = grade(player(name), pool)
        glog.note(what, f'{g["score"]:.3f}, by expected counts: {g["misses"]:.2f} misses and {g["false_alarms"]:.2f} false alarms')
    electrical = {'steps': [s for s in ref['steps'] if s['step'] in WORLD['electrical']]}
    e = grade(electrical, pool)
    passed = [u['id'] for u, p in zip(pool['units'], e['chances']) if not u['sound'] and p < 0.5]
    glog.note('electrical tests alone', f'PLUGS\'s plan without its inspections lets {e["misses"]:.2f} of {e["faulty"]} faulty units through, by expected '
                                        f'count. It refuses these {len(passed)} with a chance under one half: {", ".join(passed)}')

    verdict = 'pass' if r['misses'] < 0.5 and r['false_alarms'] < 0.5 else 'fail'
    return common.summary(ctx, STAGE, verdict, round(r['score'], 4), ['predict', 'line', 'world', 'grade'],
                          grades={k: {kk: v[kk] for kk in ('score', 'misses', 'faulty', 'false_alarms', 'sound', 'clean_pass', 'usd', 'earlier_prompt') if kk in v}
                                  for k, v in grades.items()},
                          predictions=registered, measured=[{'what': w, 'value': round(v, 4), 'unit': u} for w, v, u in measured],
                          joints=joints, placed={'machine': len(parts['smd']), 'leads': len(parts['tht'])},
                          inspection_only=passed, pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s03-units.json'},
                          says=f"PLUGS's plan, by expected counts: {r['faulty'] - r['misses']:.3f} of {r['faulty']} faulty units caught and "
                               f"{r['false_alarms']:.3f} of {r['sound']} sound ones refused; all {r['faulty'] + r['sound']} graded right "
                               f"{100 * r['clean_pass']:.1f} % of the time. The electrical tests alone let {e['misses']:.2f} through.", figures=[])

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
