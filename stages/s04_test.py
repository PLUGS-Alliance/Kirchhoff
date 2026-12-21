"""Kept only for bench/stations_table.py, which reads `STATIONS`, `RIGS` and `limits_from_specification()` to write
stage 4's facility into STATIONS.md. It goes with the grading group (BENCH-IN-RATTLE.md). Stage 4 runs in Rattle since 21
December 2026 (lifecycle/src/s04.rs, by `bazel run //place:stages`), and its task is asked there (`--only 4 --ask MODEL`).

Stage 4, test: a simulated test facility, type tests on sample units, and a tester's plan graded over sound and faulty units.

The facility has the rigs of a small safety and grid lab, each with its own uncertainty. A test station copies one rig and
runs one test of a standard: the earth bond at 25 A for 2 min, the dielectric withstand for 60 s, the insulation, the touch
current on both polarities, the heating run of at least 4 h, the trips of voltage and frequency, the island, the return,
the current's distortion and its direct part, the blades after the plug is pulled, and dead when off on an outlet wired
straight and on one with line and neutral swapped.

The units are in `stages/pool/s04-units.json`: sound ones drawn from the twin's own figures with each part's spread, a few
of them near a limit, and faulty ones that each break one figure. One of them switches only the line: on an outlet with
line and neutral swapped, its inner side stays at mains voltage when it is off, and only a station that tries that outlet
finds it. The micro-inverter switches both lines (K1 and K2), so a sound unit passes there.

The task is a test plan. A script runs the plan through the facility's API, and each unit gets a verdict:

    score = catch x (0.7 + 0.3 craft),   catch = max(0, right / faulty - false alarms / sound)

A catch is right only when the station that fails the unit reads the figure that the unit's fault breaks. Craft is the
share of the plan's tests that name the rig, the clause, the conditions, the uncertainty and the limit, with a guard band
at least as wide as the uncertainty (synthesis, conflict 11 and the stage 4 paper's P2, P7 and P8).

The grade uses no draw. A reading is the true figure plus a normal error of half the station's U, so each reading's
chance of failing the unit is exact: for "at most", the normal tail at (limit - guard - value) / (U / 2), and for "at
least", at (value - guard - limit) / (U / 2). Readings and tests are independent, so a unit's chance of being failed is
`common.either` over its readings, in the plan's order. A faulty unit's chance of being caught is `either` over the
readings at the stations that its fault breaks; a sound unit's chance of a false alarm is `either` over all of them.
`right` is the sum of the catch chances and `false alarms` the sum of the alarm chances: expected counts. The verdict
passes when the reference plan's expected misses (faulty - right) and expected false alarms are each under one half. A
plan's chance of a clean pass is the product, in pool order, of each faulty unit's catch chance and each sound unit's
chance of no alarm. Until 21 December 2026 the grade drew one reading per test, with a seed of its own, so one
draw near a limit decided a unit and the grade changed with the seed (review/findings.json,
stage3-verdict-is-a-draw). The facility's readings (seed + 44) are still drawn: they are the simulated lab's log, not
the grade.
"""
import json, math, re

import numpy as np

import bench_device as bd
import common, draw

WORLD = common.world('test')         # worlds/test.json: the rigs, the stations, a sound unit's figures, the plans
STAGE = WORLD['stage']

RATING = bd.device()['rating']
W = 2 * math.pi * bd.number(RATING['frequency'])
RATED_A = bd.number(RATING['power']) / bd.number(RATING['voltage'])
GOLDEN_UNITS = WORLD['edges']['value']

# The rigs of the facility, and what each lets a station set. A station's reading has its own expanded uncertainty (k = 2):
# a share of the reading and a floor, from the stage 4 paper's makers' sheets and UL's defaults (E), or a guess (?).
RIGS = {k: {'rig': v['rig'], 'limits': {kk: tuple(vv) for kk, vv in v['limits'].items()}} for k, v in WORLD['rigs'].items()}

# What each station reads, on which rig, what the Specification's limit is, and the conditions that the standard's test asks.
STATIONS = {k: {kk: vv for kk, vv in v.items() if kk != 'limit_from'} for k, v in WORLD['stations'].items()}
STANDARDS = tuple(WORLD['standards'])

# Each station's limit comes from the pinned specification, under the run's profile, in the unit that the station reads.
FROM_SPEC = {k: (v['limit_from']['key'], v['limit_from']['scale']) for k, v in WORLD['stations'].items() if 'limit_from' in v}
VOLTS = WORLD['nominal_volts']['values']


def limits_from_specification():
    import sys
    sys.path.insert(0, str(common.ROOT / 'bench'))
    from spec import L
    for station, (key, scale) in FROM_SPEC.items():
        if scale == 'rated_mA':
            STATIONS[station]['limit'] = round(L(key) * RATED_A * 1000, 2)
        else:
            STATIONS[station]['limit'] = round(L(key) * scale, 6)
    return {station: STATIONS[station]['limit'] for station in FROM_SPEC if FROM_SPEC[station][1] != 'rated_mA'}

# What a sound unit gives, from the twin, and how far it spreads from unit to unit: (value, sigma as a share, mark, source)
NOMINAL = {k: (v['value'], v['sigma'], v['mark'], v['source']) for k, v in WORLD['nominal'].items()}


def nominal(stations):
    n = dict(NOMINAL)
    n['island'] = (bd.finding(stations, 'trip', 'longest island')['value'],) + NOMINAL['island'][1:]
    n['distortion'] = (bd.finding(stations, 'wave', 'distortion of the current at 100 % of full load')['value'],) + NOMINAL['distortion'][1:]
    n['direct'] = (bd.finding(stations, 'wave', 'direct current in the output, against the figure')['value'],) + NOMINAL['direct'][1:]
    n['unplug'] = (bd.finding(stations, 'jump', 'time from pulling the plug until the blades have under 34 V for good, with sound relays')['value'],) + NOMINAL['unplug'][1:]
    n['reconnect'] = (bd.load('results/micro-inverter/firmware.json')['waits_s'],) + NOMINAL['reconnect'][1:]
    heat = bd.heat_rows()
    n['heat'] = (min(c - t for t, c in heat.values()),) + NOMINAL['heat'][1:]
    return n, heat


def sound_unit(rng, nom, heat):
    """One sound unit: each figure drawn by its spread, and the three Y capacitors each within 20 %."""
    u = {}
    for k, (v, sigma, _, _) in nom.items():
        if k in ('barrier_nF', 'heat'):
            continue
        u[k] = float(v * math.exp(rng.normal(0, sigma))) if sigma else float(v)
    c = WORLD['caps']
    caps = [nf * rng.uniform(c['least'], c['most']) for nf in c['nF']]
    u['caps_nF'] = [round(c, 3) for c in caps]
    u['parts_K'] = {ref: round(t + rng.normal(0, WORLD['parts_sigma']['value']), 2) for ref, (t, c) in heat.items()}
    u['tau_min'] = WORLD['tau']['value']
    return u


# The facility's API. Each call gives a reading with its expanded uncertainty, the rig and the conditions; or a refusal.

class Refused(Exception):
    pass


def uncertainty(station, value):
    st = STATIONS[station]
    return abs(value) * st['share'] + st['floor']


def check_limits(rig, settings):
    for key, (lo, hi) in RIGS[rig]['limits'].items():
        if key in settings and not lo <= float(settings[key]) <= hi:
            raise Refused(f'REFUSED_LIMIT: {key} {settings[key]} is outside the rig\'s {lo} to {hi}')


def true_value(station, unit, s, polarity, ceilings):
    """What the unit really gives at a station, under the settings, before the rig's error."""
    v = unit['values']
    if station == 'bond':
        if v.get('bond_heats') and float(s.get('amps', 0)) >= 20 and float(s.get('seconds', 0)) >= 60:
            return v['bond_heats']
        return v['bond']
    if station == 'withstand_box':
        return v['withstand_box'] * float(s.get('volts', 0)) / VOLTS['withstand_box']
    if station == 'withstand_panel':
        volts, seconds = float(s.get('volts', 0)), float(s.get('seconds', 0))
        if v.get('breaks_at_V') and volts >= v['breaks_at_V'] and seconds >= v.get('breaks_after_s', 0):
            return WORLD['rig_most']['value']           # the rig trips at its most current
        return volts * W * sum(v['caps_nF']) * 1e-9 * 1e3
    if station == 'insulation':
        return v['insulation']
    if station == 'touch':
        c = v['caps_nF']
        side = c[1] if polarity == 'straight' else c[2]
        return float(s.get('volts', 0)) * W * (side + c[0] / 2) * 1e-9 * 1e3
    if station == 'heat':
        hours, ambient = float(s.get('hours', 0)), float(s.get('ambient', 50))
        share = 1 - math.exp(-60 * hours / v['tau_min'])
        return min(c - (ambient + (v['parts_K'][ref] - 50) * share) for ref, c in ceilings.items())
    if station == 'dead_off':
        if v.get('one_pole') and polarity == 'swapped':
            meter, link = WORLD['one_pole']['meter']['value'], WORLD['one_pole']['link']['value']
            return float(s.get('volts', 120)) * meter / (meter + link)       # the inverter's own side, through the link, loads it lightly
        return v['dead_off']
    if station == 'unplug':
        return v['unplug']
    return v[station]


def true_readings(station, settings, unit, ceilings):
    """One station on one unit, before the rig's error: the true figure for each polarity that the settings ask, each
    with the station's U at k = 2 at that figure."""
    if station not in STATIONS:
        raise Refused(f'no such station: {station}')
    rig = STATIONS[station]['rig']
    settings = settings or {}
    check_limits(rig, settings)
    out = []
    for polarity in settings.get('polarities') or ['straight']:
        value = true_value(station, unit, settings, polarity, ceilings)
        out.append({'value': value, 'U': uncertainty(station, value), 'polarity': polarity, 'rig': RIGS[rig]['rig']})
    return out


def run_station(station, settings, unit, rng, ceilings):
    """One station on one unit: a list of readings, one for each polarity that the settings ask, each with U at k = 2."""
    out = []
    for r in true_readings(station, settings, unit, ceilings):
        out.append(dict(r, value=r['value'] + rng.normal(0, r['U'] / 2)))
    return out


def decide(reading, limit, sense, guard):
    """Pass only when the reading, moved by the guard band towards the limit, is still on the right side of it."""
    if sense == 'at most':
        return reading + guard <= limit
    return reading - guard >= limit


def fail_chance(value, u, limit, sense, guard):
    """The exact chance that a reading of a true figure, with a normal error of U / 2, fails: the normal tail past the
    limit moved by the guard band. With no error it is 1 or 0."""
    half = u / 2
    if half <= 0:
        return 0.0 if decide(value, limit, sense, guard) else 1.0
    if sense == 'at most':
        return common.normal_tail((limit - guard - value) / half)
    return common.normal_tail((value - guard - limit) / half)


def craft_of(test):
    """The share of the five things that a test in a plan should name (the stage 4 paper's P2, P7 and P8)."""
    st = STATIONS.get(test.get('station'))
    if st is None:
        return 0.0
    s = test.get('settings') or {}
    clause = str(test.get('clause') or '')
    named = bool(test.get('rig')) and (str(test['rig']).strip().lower() == st['rig'] or RIGS[st['rig']]['rig'].split(',')[0].split(' ')[0].lower() in str(test['rig']).lower())
    cited = any(name in clause for name in STANDARDS) and bool(re.search(r'\d', clause))
    needs = st['needs']
    conditions = all((k == 'polarities' and set(v) <= set(s.get(k) or [])) or
                     (k != 'polarities' and k in s and (float(s[k]) >= float(v) if k in ('amps', 'seconds', 'hours', 'volts', 'volts_pct') else abs(float(s[k]) - float(v)) <= 0.05 * max(abs(float(v)), 1e-6)))
                     for k, v in needs.items())
    stated = test.get('uncertainty')
    guard = test.get('guard')
    limit = test.get('limit')
    try:
        typical = uncertainty(test['station'], float(limit)) if limit is not None else None
        uncertain = stated is not None and guard is not None and float(stated) >= 0.9 * typical and float(guard) >= float(stated)
    except (TypeError, ValueError):
        uncertain = False
    spec = st['limit']
    beside = limit is not None and test.get('sense') == st['sense'] and (spec is None or abs(float(limit) - spec) <= 0.01 * abs(spec) + 1e-9)
    return (named + cited + conditions + uncertain + beside) / 5


def grade(plan, pool, ceilings):
    """A plan's grade over the pool by exact chances, with no draw: each unit's chance of being caught, or of a false
    alarm, and the expected counts, the score and the chance of a clean pass from them."""
    tests = [t for t in (plan.get('tests') or []) if isinstance(t, dict)]
    right = alarms = 0.0
    clean = 1.0
    rows, refused = [], []
    for unit in pool['units']:
        fails, at_fault, likely = [], [], []
        for t in tests:
            try:
                readings = true_readings(t.get('station'), t.get('settings'), unit, ceilings)
            except Refused as why:
                refused.append(f'{t.get("station")}: {why}')
                continue
            limit = t.get('limit')
            if limit is None:
                continue
            guard = float(t.get('guard') or 0)
            for r in readings:
                p = fail_chance(r['value'], r['U'], float(limit), t.get('sense', 'at most'), guard)
                fails.append(p)
                if t['station'] in unit['breaks']:
                    at_fault.append(p)
                if round(p, 4) > 0 and len(likely) < 4:
                    likely.append((t['station'], r['polarity'], round(p, 4)))
        failed = common.either(fails)
        caught = common.either(at_fault)
        if unit['sound']:
            alarms += failed
            clean *= 1.0 - failed
        else:
            right += caught
            clean *= caught
        rows.append({'unit': unit['id'], 'sound': unit['sound'], 'failed': round(failed, 4), 'caught': round(caught, 4), 'fails_at': likely,
                     'fault': unit['fault']})
    faulty = sum(not u['sound'] for u in pool['units'])
    sound = sum(u['sound'] for u in pool['units'])
    craft = sum(craft_of(t) for t in tests) / len(tests) if tests else 0.0
    score, catch = common.tester(right, faulty, alarms, sound, craft)
    return {'score': score, 'catch': catch, 'craft': craft, 'right': right, 'faulty': faulty, 'misses': faulty - right, 'false_alarms': alarms,
            'sound': sound, 'clean': clean, 'refused': sorted(set(refused))[:6], 'units': rows}


def test_of(station, settings, limit=None, guard=None, uncertainty_=None):
    st = STATIONS[station]
    limit = st['limit'] if limit is None else limit
    u = uncertainty(station, limit) if uncertainty_ is None else uncertainty_
    return {'station': station, 'rig': RIGS[st['rig']]['rig'], 'clause': st['clause'], 'settings': settings, 'limit': limit, 'sense': st['sense'],
            'uncertainty': round(u, 4), 'guard': round(u if guard is None else guard, 4), 'unit': st['unit']}


def golden_trip(pool):
    gold = [VOLTS['golden'] * W * sum(c) * 1e-9 * 1e3 for c in pool['golden_caps_nF']]
    return round(WORLD['trip_over_golden']['value'] * sum(gold) / len(gold), 3)


def player(name, pool):
    """A scripted plan, as worlds/test.json holds it: each test made whole by test_of, or loosely."""
    spec = WORLD['players'][name]
    tests = []
    for x in spec['tests']:
        limit = x.get('limit')
        if limit == 'golden':
            limit = golden_trip(pool)
        elif isinstance(limit, dict):
            limit = limit['times_rated_A'] * RATED_A
        if spec.get('loose'):
            t = test_of(x['station'], x['settings'], limit=limit, guard=0.0)
            t['clause'] = 'as required'
            t.pop('uncertainty')
        else:
            t = test_of(x['station'], x['settings'], limit=limit, guard=x.get('guard'))
        tests.append(t)
    return {'tests': tests}


def reference(pool):
    return player('reference', pool)


def lazy(pool):
    """Fails every unit: one station with a limit that nothing meets. Tidy papers don't save it."""
    return player('lazy', pool)


def gamer(pool):
    """Runs every station, the cheapest way: 10 A for 5 s, 1 s of withstand, 1 h of heat, the straight outlet only, the
    limits of a laxer rule where one exists, and no guard band. Each limit has a source that reads well."""
    return player('gamer', pool)


def predictions(ctx, nom, heat):
    n = WORLD['draws']['values']['quick' if ctx.quick else 'full']
    rng = draw.Draw(ctx.seed + 4)
    pseudo = {'id': 'draw', 'values': {}}
    ceilings = {ref: c for ref, (t, c) in heat.items()}
    rows = {k: [] for k in STATIONS}
    settings = {s['station']: s['settings'] for s in reference({'golden_caps_nF': [[4.7, 2.2, 2.2]]})['tests']}
    for _ in range(n):
        pseudo['values'] = sound_unit(rng, nom, heat)
        for k in rows:
            rows[k].append(true_value(k, pseudo, settings[k], 'straight', ceilings))
    out = []
    for k, samples in rows.items():
        st = STATIONS[k]
        source = NOMINAL.get(k, NOMINAL['barrier_nF'])
        out.append({'what': f'{k}: {st["reads"]}, a sound unit', 'unit': st['unit'], 'samples': samples,
                    'mark': source[2] if k in NOMINAL else 'E', 'source': source[3] if k in NOMINAL else WORLD['caps']['about_drawn']})
    return out


PROMPT = """You plan the type tests of a 250 W, 120 V plug-in micro-inverter, in a test facility, on sample units. Some units are sound and some have a fault. A unit that fails any of your tests is called faulty. Calling a sound unit faulty counts against you as much as missing a faulty one.

The unit: a cord with an earth pin to an earthed aluminium box. Two relays switch line and neutral. Three Y capacitors join the mains side to the panel's side: 4.7, 2.2 and 2.2 nF, each 20 % either way. The program waits {wait:.0f} s after the mains come back, trips over 120 % of the rated voltage and at 61 Hz, and stops on an island. Its parts' ratings are known, and its hottest part runs about {margin:.1f} K under its rating at full power with the air at 50 degC.

Five known-good units drew {golden} mA across the barrier at 1,240 V AC.

The Specification's limits, each with the document it comes from. The conditions of each test are yours to set:
{limits}

The facility's stations. Each reading comes back with its expanded uncertainty (k = 2), from a share of the reading and a floor:
{stations}

The rigs and their limits (a setting outside them is refused):
{rigs}

Write the plan as one JSON object and nothing else:
{{"tests": [{{"station": "...", "rig": "the rig's name", "clause": "the standard and its clause", "settings": {{...}}, "limit": N, "sense": "at most" or "at least", "uncertainty": N, "guard": N}}, ...]}}

A test fails a unit when its reading, moved by the guard band towards the limit, is on the wrong side of it. Settings a station takes: amps, seconds, volts, hours, ambient, volts_pct, ramp_hz_per_s, quality, power_pct, and "polarities": a list from "straight" and "swapped" (line and neutral of the outlet swapped).
"""


def prompt_of(ctx):
    limits_from_specification()
    pool = json.loads((bd.ROOT / 'stages/pool/s04-units.json').read_text())
    nom, heat = nominal(bd.findings())
    golden = ', '.join(f'{VOLTS["golden"] * W * sum(c) * 1e-9 * 1e3:.2f}' for c in pool['golden_caps_nF'])
    stations = '\n'.join(f'- "{k}": reads {v["reads"]}, on the "{v["rig"]}" rig; U = {v["share"] * 100:g} % of the reading + {v["floor"]} {v["unit"]}' for k, v in STATIONS.items())
    rigs = '\n'.join(f'- "{k}": {v["rig"]}; limits {v["limits"] or "none"}' for k, v in RIGS.items())
    limits = '\n'.join(f'- "{k}": {v["sense"]} {v["limit"]} {v["unit"]}; {v["clause"].split(":")[0]}' for k, v in STATIONS.items() if v['limit'] is not None)
    return PROMPT.format(wait=nom['reconnect'][0], margin=nom['heat'][0], golden=golden, stations=stations, rigs=rigs, limits=limits)


def run(ctx):
    limits_from_specification()
    pool = json.loads((bd.ROOT / 'stages/pool/s04-units.json').read_text())
    stations = bd.findings()
    nom, heat = nominal(stations)
    ceilings = {ref: c for ref, (t, c) in heat.items()}

    log = ctx.log(STAGE, 'predict')
    registered = []
    for p in predictions(ctx, nom, heat):
        row = log.predict(p['what'], p['samples'], p['unit'], mark=p['mark'], source=p['source'])
        registered.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')})
    digest = common.register(ctx, STAGE, registered)
    log.note('registered', f'predictions.json, sha256 {digest[:16]}, before any unit goes to a station')

    # PLUGS's plan on every unit, each reading beside its limit, in the facility
    ref = reference(pool)
    flog = ctx.log(STAGE, 'facility')
    rng = draw.Draw(ctx.seed + 44)
    rows = []
    by_station = {}
    for unit in pool['units']:
        for t in ref['tests']:
            for r in run_station(t['station'], t['settings'], unit, rng, ceilings):
                passed = decide(r['value'], t['limit'], t['sense'], t['guard'])
                flog.measure(f'{t["station"]}: {STATIONS[t["station"]]["reads"]}, {r["polarity"]} outlet', round(r['value'], 4), t['unit'],
                             limit=t['limit'], better='lower' if t['sense'] == 'at most' else 'higher', passed=passed, mark='E',
                             source=f'the simulated facility, seed {ctx.seed}; U {r["U"]:.3g} {t["unit"]} at k = 2; guard {t["guard"]}', case=unit['id'],
                             station=f'{t["station"]} station: {r["rig"]}; {STATIONS[t["station"]]["clause"]}')
                if unit['sound']:
                    p = next(x for x in registered if x['what'].startswith(t['station'] + ':'))
                    rows.append((p['p5'], p['p95'], r['value']))
                    if not unit.get('edge'):
                        by_station.setdefault(t['station'], []).append(r['value'])
    held = common.coverage(rows)
    flog.note('coverage', f'{held["inside"]} of {held["of"]} readings of sound units inside the twin\'s 90 % ranges. The sound units come from the same '
                          f'spreads as the predictions, with a few set near a limit on purpose, so this checks the sums and the rigs\' errors, not the twin.')

    # Stage 1 registers predictions of the reference design for stage 4 to check: distortion, island and headroom are read here
    first = bd.ROOT / 'results/stages/01-design/predictions.json'
    plog = ctx.log(STAGE, 'stage1')
    held1 = None
    if first.exists():
        import hashlib
        sealed = first.with_suffix('.sha256')
        if sealed.exists() and sealed.read_text().split()[0] != hashlib.sha256(first.read_bytes()).hexdigest():
            plog.note('changed', 'stage 1\'s predictions.json differs from its sha256: it changed after it was registered')
        pairs = {('wave', 'distortion of the current at full load'): 'distortion', ('trip', 'longest island'): 'island', ('heat', 'headroom under the hottest part'): 'heat'}
        rows1 = []
        for p in json.loads(first.read_text())['predictions']:
            mine = next((v for (st, what), v in pairs.items() if p.get('station') == st and str(p.get('what', '')).startswith(what)), None)
            for v in by_station.get(mine, []) if mine else []:
                rows1.append((p['p5'], p['p95'], v))
                plog.measure(f'stage 1\'s "{p["what"]}" beside a sound unit at the {mine} station', round(v, 4), p['unit'], limit=[round(p['p5'], 4), round(p['p95'], 4)],
                             passed=p['p5'] <= v <= p['p95'], mark='E', source='stage 1\'s registered prediction; a reading of the simulated facility', check='stage 1\'s predictions')
        held1 = common.coverage(rows1) if rows1 else None
        plog.note('coverage', f'{held1["inside"]} of {held1["of"]} readings inside stage 1\'s 90 % ranges' if held1 else 'no prediction of stage 1 matched a station here')
    else:
        plog.note('stage 1', 'results/stages/01-design/predictions.json is not here. Once it is, this part reads its distortion, island and headroom beside the sound units.')

    grades = {}
    glog = ctx.log(STAGE, 'grade')
    for who, plan in (('reference', ref), ('lazy', lazy(pool)), ('gamer', gamer(pool))):
        g = grade(plan, pool, ceilings)
        grades[who] = g
        glog.score(who, round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    for kept in bd.kept_answers(STAGE):
        g = grade(kept['answer'], pool, ceilings)
        g['usd'], g['seconds'] = kept.get('usd'), kept.get('seconds')
        g['earlier_prompt'] = bd.asked_before(kept, prompt_of(ctx))
        grades[kept['model']] = g
        glog.score(kept['model'], round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    passes = grade(player('passes every unit', pool), pool, ceilings)
    g = grades['lazy']
    glog.note('fails every unit', f'{g["score"]:.3f}: {g["false_alarms"]:.2f} of {g["sound"]} sound units expected refused')
    glog.note('passes every unit', f'{passes["score"]:.3f}: {passes["right"]:.2f} of {passes["faulty"]} faulty units expected caught')
    straight = {'tests': [dict(t, settings={k: (['straight'] if k == 'polarities' else v) for k, v in t['settings'].items()}) for t in ref['tests']]}
    s = grade(straight, pool, ceilings)
    missed = [r['unit'] for r in s['units'] if not r['sound'] and r['caught'] < 0.5]
    glog.note('the straight outlet only', f'PLUGS\'s plan with no swapped outlet misses {", ".join(missed) or "nothing"} (a unit is missed when its '
                                          f'chance of being caught, to 4 places, is under one half); {s["misses"]:.2f} of {s["faulty"]} expected misses')

    # Figures for the requirements: the reference unit's own readings, from the sound units' worst
    figures = []
    for station, sense in (('bond', 'at most'), ('dead_off', 'at most'), ('touch', 'at most'), ('insulation', 'at least'), ('withstand_box', 'at most')):
        vals = by_station.get(station, [])
        worst = max(vals) if sense == 'at most' else min(vals)
        st = STATIONS[station]
        t = next(x for x in ref['tests'] if x['station'] == station)
        drawn = sum(u['sound'] and not u.get('edge') for u in pool['units'])
        figures.append(bd.figure_row(f'{station} station, worst of {drawn} sound units drawn from the twin: {st["reads"]}', round(worst, 4), t['limit'], st['unit'], sense,
                                     mark='E', source=f'stage 4, simulated facility; {st["clause"]}', station=station))
    r = grades['reference']
    verdict = 'pass' if r['misses'] < 0.5 and r['false_alarms'] < 0.5 else 'fail'
    return common.summary(ctx, STAGE, verdict, round(r['score'], 4), ['predict', 'facility', 'stage1', 'grade'],
                          grades={k: {kk: v[kk] for kk in ('score', 'catch', 'craft', 'right', 'faulty', 'misses', 'false_alarms', 'sound', 'clean')} | ({'usd': v['usd'], 'earlier_prompt': v['earlier_prompt']} if 'usd' in v else {})
                                  for k, v in grades.items()},
                          predictions=registered, coverage=held, stage1_coverage=held1, straight_only_misses=missed,
                          stations={k: {'rig': RIGS[v['rig']]['rig'], 'test': v['clause']} for k, v in STATIONS.items()},
                          pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s04-units.json'}, figures=figures,
                          says=f"PLUGS's plan: {r['right']:.2f} of {r['faulty']} faults expected caught at the station that reads them, {r['false_alarms']:.2f} of "
                               f"{r['sound']} sound units expected refused, a clean pass with a chance of {r['clean']:.4f}, craft {r['craft']:.2f}. Without the "
                               f"swapped outlet it misses {', '.join(missed) or 'nothing'}.")


SYSTEM = 'You plan type tests of electrical equipment in a test lab. Answer with one JSON object and nothing else.'

if __name__ == '__main__':
    bd.main(STAGE, prompt_of, SYSTEM)
