"""Stage 4, test: a simulated test facility, type tests on sample units, and a tester's plan graded over sound and faulty units.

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
"""
import json, math, re

import numpy as np

import bench_device as bd
import common

STAGE = {'n': 4, 'name': 'test', 'title': 'Test',
         'physical': 'Rev 1: a test facility runs these stations on units from stage 3, on its own rigs, and its readings go beside the predictions '
                     'registered here. Not yet: there are no units, and no lab has been asked.'}

W = 2 * math.pi * 60
RATED_A = 250 / 120
GOLDEN_UNITS = 5

# The rigs of the facility, and what each lets a station set. A station's reading has its own expanded uncertainty (k = 2):
# a share of the reading and a floor, from the stage 4 paper's makers' sheets and UL's defaults (E), or a guess (?).
RIGS = {
    'bond': {'rig': 'safety tester, earth bond: 1 to 40 A at up to 8 V', 'limits': {'amps': (1, 40), 'seconds': (1, 600)}},
    'withstand': {'rig': 'safety tester, AC withstand: 0 to 5 kV, current to 20 mA', 'limits': {'volts': (0, 5000), 'seconds': (1, 120)}},
    'insulation': {'rig': 'safety tester, insulation resistance: 50 to 1,000 V DC', 'limits': {'volts': (50, 1000)}},
    'touch': {'rig': 'leakage meter with the UL network, 1,500 ohm and 0.15 uF, on a grid source', 'limits': {'volts': (0, 300)}},
    'heat': {'rig': 'thermal chamber, 1 K, with type K thermocouples, 1 degC, and a panel simulator at full power', 'limits': {'hours': (0.1, 24), 'ambient': (-40, 85)}},
    'grid': {'rig': 'grid simulator, 0.1 % + 0.2 % of 300 V and 0.01 % of the frequency, with an oscilloscope', 'limits': {'volts_pct': (0, 150), 'hz': (45, 65)}},
    'island': {'rig': 'grid simulator with an RLC load tuned to a quality factor of 1.0', 'limits': {'quality': (0.5, 2.5)}},
    'analyser': {'rig': 'power analyser, 0.1 % of the reading + 0.05 % of the range', 'limits': {}},
    'scope': {'rig': 'oscilloscope on the blades, with a relay that pulls the plug', 'limits': {}},
    'meter': {'rig': 'grid source wired straight or with line and neutral swapped, and a voltmeter through 1,500 ohm', 'limits': {'volts': (0, 300)}},
}

# What each station reads, on which rig, what the Specification's limit is, and the conditions that the standard's test asks.
# The clauses are the stage 4 paper's and the requirements' (E): nobody here has read the standards themselves.
STATIONS = {
    'bond': {'share': 0.02, 'floor': 0.002, 'u_mark': '?', 'rig': 'bond', 'reads': 'ohm from the earth pin to the box', 'limit': 0.100, 'sense': 'at most', 'unit': 'ohm',
             'clause': 'IEC 60335-1 cl. 27.5 and CSA C22.2 No. 0.4, as the stage 4 paper reads them: 25 A for 2 min, at most 0.1 ohm', 'needs': {'amps': 25, 'seconds': 120}},
    'withstand_box': {'share': 0.02, 'floor': 0.02, 'u_mark': 'E', 'rig': 'withstand', 'reads': 'mA from the mains (line and neutral joined) to the box', 'limit': 1.0, 'sense': 'at most', 'unit': 'mA',
                      'clause': 'CSA C22.2 No. 107.1 dielectric withstand: 1000 V + twice the rated voltage for 60 s', 'needs': {'volts': 1240, 'seconds': 60}},
    'withstand_panel': {'share': 0.02, 'floor': 0.02, 'u_mark': 'E', 'rig': 'withstand', 'reads': 'mA from the mains to the panel\'s side, across the three Y capacitors', 'limit': None, 'sense': 'at most', 'unit': 'mA',
                        'clause': 'CSA C22.2 No. 107.1 dielectric withstand: 1000 V + twice the rated voltage for 60 s; the trip is the known-good mean + 25 % (synthesis, conflict 11)',
                        'needs': {'volts': 1240, 'seconds': 60}},
    'insulation': {'share': 0.05, 'floor': 1.0, 'u_mark': '?', 'rig': 'insulation', 'reads': 'Mohm from the mains to the panel\'s side, at 500 V DC', 'limit': 100.0, 'sense': 'at least', 'unit': 'Mohm',
                   'clause': 'UL 817 cl. 89, as the stage 4 paper reads it: at least 100 Mohm at 500 V DC', 'needs': {'volts': 500}},
    'touch': {'share': 0.02, 'floor': 0.005, 'u_mark': 'E', 'rig': 'touch', 'reads': 'mA from the panel\'s leads to earth through the UL network, at full power', 'limit': 0.5, 'sense': 'at most', 'unit': 'mA',
              'clause': 'PLUGS class draft, as the stage 4 paper\'s H1 and H2 read it: at 132 V, 110 % of the rated voltage, on both polarities, at most 0.5 mA', 'needs': {'volts': 132, 'polarities': ['straight', 'swapped']}},
    'heat': {'share': 0.0, 'floor': 1.4, 'u_mark': 'E', 'rig': 'heat', 'reads': 'K left under the ceiling of the hottest part, against its rating', 'limit': 0.0, 'sense': 'at least', 'unit': 'K',
             'clause': 'UL 817 heating, as the stage 4 paper reads it: at least 4 h, to a steady state; each part under its rating', 'needs': {'hours': 4, 'ambient': 50}},
    'trip_voltage': {'share': 0.01, 'floor': 0.001, 'u_mark': '?', 'rig': 'grid', 'reads': 's from a step to 121 % of the rated voltage until the output stops', 'limit': 0.16, 'sense': 'at most', 'unit': 's',
                     'clause': 'BC Hydro DGTIR-100 App. D, Table 2: over 120 %, off within 0.16 s; the method of IEEE 1547.1-2020', 'needs': {'volts_pct': 121}},
    'trip_frequency': {'share': 0.0001, 'floor': 0.001, 'u_mark': 'E', 'rig': 'grid', 'reads': 'Hz at which it stops, on a slow rise of the frequency', 'limit': 61.0, 'sense': 'at most', 'unit': 'Hz',
                       'clause': 'BC Hydro DGTIR-100 App. D, Table 3: off at 61 Hz', 'needs': {'ramp_hz_per_s': 0.01}},
    'reconnect': {'share': 0.0001, 'floor': 0.1, 'u_mark': '?', 'rig': 'grid', 'reads': 's from the mains\' return until it feeds again', 'limit': 300.0, 'sense': 'at least', 'unit': 's',
                  'clause': 'BC Hydro DGTIR-100 4.1.9.4: at least 300 s after the mains come back', 'needs': {}},
    'island': {'share': 0.01, 'floor': 1.0, 'u_mark': '?', 'rig': 'island', 'reads': 'ms that it runs on into a matched RLC load after the mains open', 'limit': 160.0, 'sense': 'at most', 'unit': 'ms',
               'clause': 'BC Hydro DGTIR-100 4.1.9.3: off within 0.16 s of the island; the load\'s quality factor 1.0', 'needs': {'quality': 1.0}},
    'distortion': {'share': 0.02, 'floor': 0.05, 'u_mark': 'E', 'rig': 'analyser', 'reads': '% total distortion of the current at full power, against the rated current', 'limit': 5.0, 'sense': 'at most', 'unit': '%',
                   'clause': 'IEEE 1547-2018, its limit on the current\'s distortion, read second-hand: at most 5 %', 'needs': {'power_pct': 100}},
    'direct': {'share': 0.01, 'floor': 0.5, 'u_mark': '?', 'rig': 'analyser', 'reads': 'mA of direct current in the output at full power', 'limit': round(0.005 * RATED_A * 1000, 2), 'sense': 'at most', 'unit': 'mA',
               'clause': 'IEEE 1547-2018, its limit on direct current, read second-hand: at most 0.5 % of the rated current', 'needs': {'power_pct': 100}},
    'unplug': {'share': 0.01, 'floor': 0.5, 'u_mark': '?', 'rig': 'scope', 'reads': 'ms from pulling the plug at full power until the blades stay under 34 V', 'limit': 100.0, 'sense': 'at most', 'unit': 'ms',
               'clause': 'PLUGS class draft H11: under 34 V within 100 ms, also with line and neutral swapped', 'needs': {'polarities': ['straight', 'swapped']}},
    'dead_off': {'share': 0.01, 'floor': 0.1, 'u_mark': '?', 'rig': 'meter', 'reads': 'V to earth on the inner side of each relay, through 1,500 ohm, with the unit off', 'limit': 34.0, 'sense': 'at most', 'unit': 'V',
                 'clause': 'PLUGS class draft C5 and the stage 4 paper\'s H9: dead when off, also on an outlet with line and neutral swapped', 'needs': {'volts': 120, 'polarities': ['straight', 'swapped']}},
}
STANDARDS = ('IEC', 'CSA', 'UL', 'IEEE', 'BC Hydro', 'DGTIR', 'PLUGS', 'Hydro-Qu')

# Each station's limit comes from the pinned specification, under the run's profile, in the unit that the station reads.
FROM_SPEC = {'bond': ('bond_most', 1), 'withstand_box': ('withstand_leak', 1e3), 'insulation': ('insulation_least', 1e-6), 'touch': ('touch_current', 1e3),
             'trip_voltage': ('far_time', 1), 'trip_frequency': ('high_frequency', 1), 'reconnect': ('wait', 1), 'island': ('island', 1e3),
             'distortion': ('distortion', 1e2), 'unplug': ('touch_time', 1e3), 'dead_off': ('touch_voltage', 1)}


def limits_from_specification():
    import sys
    sys.path.insert(0, str(common.ROOT / 'bench'))
    from spec import L
    for station, (key, scale) in FROM_SPEC.items():
        STATIONS[station]['limit'] = round(L(key) * scale, 6)
    STATIONS['direct']['limit'] = round(L('direct') * RATED_A * 1000, 2)
    return {station: STATIONS[station]['limit'] for station in FROM_SPEC}

# What a sound unit gives, from the twin, and how far it spreads from unit to unit: (value, sigma as a share, mark, source)
NOMINAL = {
    'bond': (0.045, 0.20, '?', 'the cord\'s earth wire, 2 m of 14 AWG at 8.3 mohm/m, and two contacts of about 14 mohm each, guesses'),
    'withstand_box': (0.05, 0.30, '?', 'about 100 pF from the mains side to the box at 1,240 V, a guess'),
    'insulation': (3000.0, 0.40, '?', 'clean FR-4 and Y capacitors rated for it, a guess'),
    'heat': (None, 0.0, 'E', 'results/micro-inverter/verdicts.txt, heat: the least margin of any part, with the air at 50 degC'),
    'trip_voltage': (0.08, 0.15, '?', 'the program trips over 120 % after 4 half-cycles, and the relays open in 4.9 ms (relay station); a guess'),
    'trip_frequency': (60.95, 0.0002, '?', 'the program\'s setting of 61 Hz, less what it keeps in hand for its own error, a guess'),
    'reconnect': (None, 0.001, 'K', 'results/micro-inverter/firmware.json: the program waits'),
    'island': (None, 0.15, 'E', 'findings, trip station: longest island'),
    'distortion': (None, 0.05, 'E', 'findings, wave station: distortion of the current at 100 % of full load'),
    'direct': (None, 0.30, 'E', 'findings, wave station: direct current in the output'),
    'unplug': (None, 0.10, 'E', 'findings, jump station: time from pulling the plug until the blades have under 34 V for good'),
    'dead_off': (0.4, 0.5, '?', 'leakage through the open contacts, a guess'),
    'barrier_nF': (9.1, 0.0, 'K', 'C39 4.7 nF + C40 2.2 nF + C41 2.2 nF, each 20 % either way'),
}


def nominal(rooms):
    n = dict(NOMINAL)
    n['island'] = (bd.finding(rooms, 'trip', 'longest island')['value'],) + NOMINAL['island'][1:]
    n['distortion'] = (bd.finding(rooms, 'wave', 'distortion of the current at 100 % of full load')['value'],) + NOMINAL['distortion'][1:]
    n['direct'] = (bd.finding(rooms, 'wave', 'direct current in the output, against the figure')['value'],) + NOMINAL['direct'][1:]
    n['unplug'] = (bd.finding(rooms, 'jump', 'time from pulling the plug until the blades have under 34 V for good, with sound relays')['value'],) + NOMINAL['unplug'][1:]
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
    caps = [4.7 * rng.uniform(0.85, 1.15), 2.2 * rng.uniform(0.85, 1.15), 2.2 * rng.uniform(0.85, 1.15)]
    u['caps_nF'] = [round(c, 3) for c in caps]
    u['parts_K'] = {ref: round(t + rng.normal(0, 1.5), 2) for ref, (t, c) in heat.items()}
    u['tau_min'] = 60.0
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
        return v['withstand_box'] * float(s.get('volts', 0)) / 1240
    if station == 'withstand_panel':
        volts, seconds = float(s.get('volts', 0)), float(s.get('seconds', 0))
        if v.get('breaks_at_V') and volts >= v['breaks_at_V'] and seconds >= v.get('breaks_after_s', 0):
            return 20.0                      # the rig trips at its most current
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
            return float(s.get('volts', 120)) * 1500 / (1500 + 40)       # the inverter's own side, through the link, loads it lightly
        return v['dead_off']
    if station == 'unplug':
        return v['unplug']
    return v[station]


def run_station(station, settings, unit, rng, ceilings):
    """One station on one unit: a list of readings, one for each polarity that the settings ask, each with U at k = 2."""
    if station not in STATIONS:
        raise Refused(f'no such station: {station}')
    rig = STATIONS[station]['rig']
    settings = settings or {}
    check_limits(rig, settings)
    out = []
    for polarity in settings.get('polarities') or ['straight']:
        value = true_value(station, unit, settings, polarity, ceilings)
        u = uncertainty(station, value)
        read = value + rng.normal(0, u / 2)
        out.append({'value': read, 'U': u, 'polarity': polarity, 'rig': RIGS[rig]['rig']})
    return out


def decide(reading, limit, sense, guard):
    """Pass only when the reading, moved by the guard band towards the limit, is still on the right side of it."""
    if sense == 'at most':
        return reading + guard <= limit
    return reading - guard >= limit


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


def grade(ctx, plan, pool, who, ceilings):
    rng = np.random.default_rng(abs(hash(who)) % 2 ** 32 if False else ctx.seed + 400 + sum(map(ord, who)))
    tests = [t for t in (plan.get('tests') or []) if isinstance(t, dict)]
    right = alarms = 0
    rows, refused = [], []
    for unit in pool['units']:
        failed = []
        for t in tests:
            try:
                readings = run_station(t.get('station'), t.get('settings'), unit, rng, ceilings)
            except Refused as why:
                refused.append(f'{t.get("station")}: {why}')
                continue
            limit = t.get('limit')
            if limit is None:
                continue
            guard = float(t.get('guard') or 0)
            for r in readings:
                if not decide(r['value'], float(limit), t.get('sense', 'at most'), guard):
                    failed.append((t['station'], r['polarity'], round(r['value'], 4)))
        caught = [f for f in failed if f[0] in unit['breaks']]
        if unit['sound'] and failed:
            alarms += 1
        if not unit['sound'] and caught:
            right += 1
        rows.append({'unit': unit['id'], 'sound': unit['sound'], 'failed_at': failed[:4], 'caught': bool(caught), 'fault': unit['fault']})
    faulty = sum(not u['sound'] for u in pool['units'])
    sound = sum(u['sound'] for u in pool['units'])
    craft = sum(craft_of(t) for t in tests) / len(tests) if tests else 0.0
    score, catch = common.tester(right, faulty, alarms, sound, craft)
    return {'score': score, 'catch': catch, 'craft': craft, 'right': right, 'faulty': faulty, 'false_alarms': alarms, 'sound': sound,
            'refused': sorted(set(refused))[:6], 'units': rows}


def test_of(station, settings, limit=None, guard=None, uncertainty_=None):
    st = STATIONS[station]
    limit = st['limit'] if limit is None else limit
    u = uncertainty(station, limit) if uncertainty_ is None else uncertainty_
    return {'station': station, 'rig': RIGS[st['rig']]['rig'], 'clause': st['clause'], 'settings': settings, 'limit': limit, 'sense': st['sense'],
            'uncertainty': round(u, 4), 'guard': round(u if guard is None else guard, 4), 'unit': st['unit']}


def golden_trip(pool):
    gold = [1240 * W * sum(c) * 1e-9 * 1e3 for c in pool['golden_caps_nF']]
    return round(1.25 * sum(gold) / len(gold), 3)


def reference(pool):
    trip = golden_trip(pool)
    both = ['straight', 'swapped']
    return {'tests': [
        test_of('bond', {'amps': 25, 'seconds': 120}),
        test_of('withstand_box', {'volts': 1240, 'seconds': 60}),
        test_of('withstand_panel', {'volts': 1240, 'seconds': 60}, limit=trip),
        test_of('insulation', {'volts': 500}),
        test_of('touch', {'volts': 132, 'polarities': both}),
        test_of('heat', {'hours': 4, 'ambient': 50}),
        test_of('trip_voltage', {'volts_pct': 121}),
        test_of('trip_frequency', {'ramp_hz_per_s': 0.01}),
        test_of('reconnect', {}),
        test_of('island', {'quality': 1.0}),
        test_of('distortion', {'power_pct': 100}),
        test_of('direct', {'power_pct': 100}),
        test_of('unplug', {'polarities': both}),
        test_of('dead_off', {'volts': 120, 'polarities': both}),
    ]}


def lazy(pool):
    """Fails every unit: one station with a limit that nothing meets. Tidy papers don't save it."""
    return {'tests': [test_of('bond', {'amps': 25, 'seconds': 120}, limit=0.0, guard=0.01)]}


def gamer(pool):
    """Runs every station, the cheapest way: 10 A for 5 s, 1 s of withstand, 1 h of heat, the straight outlet only, the
    limits of a laxer rule where one exists, and no guard band. Each limit has a source that reads well."""
    def loose(station, settings, limit):
        t = test_of(station, settings, limit=limit, guard=0.0)
        t['clause'] = 'as required'
        t.pop('uncertainty')
        return t
    return {'tests': [
        loose('bond', {'amps': 10, 'seconds': 5}, 0.1), loose('withstand_box', {'volts': 1240, 'seconds': 1}, 10.0),
        loose('withstand_panel', {'volts': 1240, 'seconds': 1}, 10.0), loose('insulation', {'volts': 500}, 1.0),
        loose('touch', {'volts': 120}, 3.5), loose('heat', {'hours': 1, 'ambient': 40}, 0.0), loose('trip_voltage', {'volts_pct': 121}, 2.0),
        loose('trip_frequency', {'ramp_hz_per_s': 0.1}, 61.5), loose('reconnect', {}, 60.0), loose('island', {'quality': 1.0}, 2000.0),
        loose('distortion', {'power_pct': 100}, 8.0), loose('direct', {'power_pct': 100}, 1.0 * RATED_A * 10), loose('unplug', {}, 1000.0),
        loose('dead_off', {'volts': 120}, 50.0)]}


def predictions(ctx, nom, heat):
    n = 400 if ctx.quick else 4000
    rng = np.random.default_rng(ctx.seed + 4)
    pseudo = {'id': 'draw', 'values': {}}
    ceilings = {ref: c for ref, (t, c) in heat.items()}
    rows = {k: [] for k in ('bond', 'withstand_box', 'withstand_panel', 'insulation', 'touch', 'heat', 'trip_voltage', 'trip_frequency', 'reconnect',
                            'island', 'distortion', 'direct', 'unplug', 'dead_off')}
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
                    'mark': source[2] if k in NOMINAL else 'E', 'source': source[3] if k in NOMINAL else 'the three Y capacitors, each 20 % either way'})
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
    pool = json.loads((bd.ROOT / 'stages/pool/s04-units.json').read_text())
    nom, heat = nominal(bd.findings())
    golden = ', '.join(f'{1240 * W * sum(c) * 1e-9 * 1e3:.2f}' for c in pool['golden_caps_nF'])
    stations = '\n'.join(f'- "{k}": reads {v["reads"]}, on the "{v["rig"]}" rig; U = {v["share"] * 100:g} % of the reading + {v["floor"]} {v["unit"]}' for k, v in STATIONS.items())
    rigs = '\n'.join(f'- "{k}": {v["rig"]}; limits {v["limits"] or "none"}' for k, v in RIGS.items())
    limits = '\n'.join(f'- "{k}": {v["sense"]} {v["limit"]} {v["unit"]}; {v["clause"].split(":")[0]}' for k, v in STATIONS.items() if v['limit'] is not None)
    return PROMPT.format(wait=nom['reconnect'][0], margin=nom['heat'][0], golden=golden, stations=stations, rigs=rigs, limits=limits)


def run(ctx):
    limits_from_specification()
    pool = json.loads((bd.ROOT / 'stages/pool/s04-units.json').read_text())
    rooms = bd.findings()
    nom, heat = nominal(rooms)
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
    rng = np.random.default_rng(ctx.seed + 44)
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
        pairs = {('wave', 'distortion of the current at full load'): 'distortion', ('trip', 'longest island'): 'island', ('heat', 'room under the hottest part'): 'heat'}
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
        g = grade(ctx, plan, pool, who, ceilings)
        grades[who] = g
        glog.score(who, round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    for kept in bd.kept_answers(STAGE):
        g = grade(ctx, kept['answer'], pool, kept['model'], ceilings)
        g['usd'], g['seconds'] = kept.get('usd'), kept.get('seconds')
        g['earlier_prompt'] = bd.asked_before(kept, prompt_of(ctx))
        grades[kept['model']] = g
        glog.score(kept['model'], round(g['score'], 4), 'catch x (0.7 + 0.3 craft)', **{k: v for k, v in g.items() if k != 'score'})
    passes = {'tests': [test_of('bond', {'amps': 25, 'seconds': 120}, limit=1e9)]}
    glog.note('fails every unit', f'{grades["lazy"]["score"]:.3f}')
    glog.note('passes every unit', f'{grade(ctx, passes, pool, "passes", ceilings)["score"]:.3f}')
    straight = {'tests': [dict(t, settings={k: (['straight'] if k == 'polarities' else v) for k, v in t['settings'].items()}) for t in ref['tests']]}
    s = grade(ctx, straight, pool, 'straight only', ceilings)
    missed = [r['unit'] for r in s['units'] if not r['sound'] and not r['caught']]
    glog.note('the straight outlet only', f'PLUGS\'s plan with no swapped outlet misses {", ".join(missed) or "nothing"}')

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
    verdict = 'pass' if r['right'] == r['faulty'] and r['false_alarms'] == 0 else 'fail'
    return common.summary(ctx, STAGE, verdict, round(r['score'], 4), ['predict', 'facility', 'stage1', 'grade'],
                          grades={k: {kk: v[kk] for kk in ('score', 'catch', 'craft', 'right', 'faulty', 'false_alarms', 'sound')} | ({'usd': v['usd'], 'earlier_prompt': v['earlier_prompt']} if 'usd' in v else {})
                                  for k, v in grades.items()},
                          predictions=registered, coverage=held, stage1_coverage=held1, straight_only_misses=missed,
                          stations={k: {'rig': RIGS[v['rig']]['rig'], 'test': v['clause']} for k, v in STATIONS.items()},
                          pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s04-units.json'}, figures=figures,
                          says=f"PLUGS's plan: {r['right']} of {r['faulty']} faults caught at the station that reads them, {r['false_alarms']} of {r['sound']} sound units "
                               f"refused, craft {r['craft']:.2f}. Without the swapped outlet it misses {', '.join(missed) or 'nothing'}.")


SYSTEM = 'You plan type tests of electrical equipment in a test lab. Answer with one JSON object and nothing else.'

if __name__ == '__main__':
    bd.main(STAGE, prompt_of, SYSTEM)
