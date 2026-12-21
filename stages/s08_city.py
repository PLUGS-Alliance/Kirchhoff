"""Stage 8, the city: a substation's worth of homes, with the units as a crowd.

One unit's return after an outage is a rule: wait 300 s of steady voltage, then ramp to full over 300 s (Specification
H10 and H1). A city has thousands of units that all see the same outage end at the same instant. If they share a wait
and step to full, the substation sees the whole fleet come back in one second. If they ramp, it sees the fleet climb.
This stage rolls the homes on a substation's feeders into one load and one fleet, second by second over 30 minutes, for
three events: the return after an outage, a supply dip that trips every unit at once, and a step in the price of power.

Seven fleets return after the outage, so the stage can compare spread waits with identical ones: A, this device; B,
spread waits and a ramp; C, identical waits and a step; D, a random delay and a step, which IEEE 1547 allows small units
and H1 does not; E, no wait; F, a 50 s ramp; and the rooftop systems on the same feeders, hardwired and not built to the
Specification. Each unit's own curve comes from the twin: the device waits 305.8 s and reaches 95 % of its rating
286.53 s after its first power, and its greatest rise in any one second is 1.87 % in its sun check (verdicts.txt) and 2.7 % in GAPS 14.

What runs is the check of the stages paper for the crowd, and a design check of each fleet's declaration.
"""
import numpy as np

import common, place

STAGE = {'n': 8, 'name': 'city', 'title': 'The city',
         'physical': "Rev 3: a wire owner's substation data around real outages, with the share of homes that have a unit",
         'rev': 'Rev 0, digital'}

WHY_NOT_YET = ("The physical half needs a wire owner's 1-second data at one substation through a few real outages and "
               'restorations, with a count of the units on its feeders. A test station can show one unit\'s wait and ramp '
               '(the twin does now); only the grid shows a crowd. Rev 3.')

HORIZON = 1800      # seconds after the event
ok = lambda row: row['passed']
SHARE = 0.05


def inputs(ctx):
    d = ctx.device
    num = lambda text: float(text.split()[0])
    I = place.Inputs()
    I.fixed('device_power', num(d['rating']['power'][0]), 'W', 'K', 'devices/micro-inverter.json, rating.power')
    I.fixed('panel_dc', round(num(d['panel']['best_voltage'][0]) * num(d['panel']['best_current'][0]), 1), 'W', 'K', "devices/micro-inverter.json, panel")
    I.fixed('device_share', 0.932, 'share', 'E', 'GAPS.md, closed gap 13, from the twin')
    I.fixed('wait_rule', num(d['rules']['wait'][0]), 's', 'K', 'devices/micro-inverter.json rules.wait: BC Hydro DGTIR-100 cl 4.1.9.4; Specification H10')
    I.fixed('ramp_rule', num(d['rules']['ramp'][0]), 's', 'E', 'devices/micro-inverter.json rules.ramp: IEEE 1547 cl 4.10.3, read second-hand; Specification H1')
    I.fixed('step_rule', num(d['rules']['ramp_step'][0]), '% of rating in 1 s', 'E', 'devices/micro-inverter.json rules.ramp_step: IEEE 1547 cl 4.10.3, read second-hand')
    I.fixed('wait_twin', 305.8, 's', 'E', 'results/micro-inverter/verdicts.txt: the program waits 305.8 s (the twin)')
    I.fixed('t95_twin', 286.53, 's', 'E', 'results/micro-inverter/verdicts.txt, sun: first power to 95 % of the rating (the twin)')
    I.range('unit_step', 1.87, 2.3, 2.7, '% of rating in 1 s', 'E',
            "the twin's greatest 1 s rise after a start: 1.87 % (verdicts.txt, sun) to 2.7 % (GAPS.md, gap 14)", low=1.87, high=2.7)
    I.fixed('crowd_rule', 20, '% of the fleet in 1 s', '?',
            "H1's 20 % a unit, applied to the fleet: a PLUGS reading, no rule sets a crowd's step")
    I.range('homes', 6000, 12000, 24000, 'homes', '?', "a guess: the homes on one urban substation's feeders", low=1000)
    I.range('adoption', 0.01, 0.05, 0.20, 'share of homes', '?', 'a guess: homes with a unit')
    I.range('sun', 0.3, 0.7, 0.95, 'share', '?', "a guess: the light when the event comes, as a share of the unit's full output", high=1.0)
    I.range('home_kw', 0.8, 1.5, 2.5, 'kW', '?', "a guess: a home's load in that hour, after diversity", low=0.3)
    I.range('pickup', 1.5, 2.0, 3.0, 'times', '?', 'a guess: cold load pickup, the load just after a long outage over the load before it', low=1.0)
    I.range('pickup_tau', 10, 20, 40, 'min', '?', 'a guess: how fast cold load pickup fades', low=2)
    I.range('roof_share', 0.02, 0.05, 0.10, 'share of homes', '?', 'a guess: homes with a hardwired rooftop system')
    I.range('rooftop', 4, 7, 10, 'kW', '?', 'a guess: a rooftop system, DC')
    I.range('roof_ramped', 0.3, 0.5, 0.8, 'share', '?', 'a guess: rooftop inverters set to IEEE 1547-2018, which ramp; the rest wait 300 s and step', high=1.0)
    I.range('street_units', 6, 8, 12, 'units', '?', 'a guess: the units on one transformer (stage 7)', low=2)
    I.range('latency', 1, 2, 10, 's', '?', 'a guess: how long a linked unit takes to act on a price it is sent', low=0.1)
    return I


# ---- one fleet's return ---------------------------------------------------------------------------------------------

def shape(ramp):
    """One unit's output, a share of its rating, each second after its first power: linear to full, or a step."""
    j = np.arange(HORIZON)
    return np.ones(HORIZON) if ramp <= 0 else np.minimum(1.0, (j + 1) / ramp)


def fleet(rng, count, decl, t0=0.0):
    """The share of the fleet's rating that is back each second, and the greatest 1 s step, for each draw.

    Units that start in the same second take their greatest steps together (same firmware, same light), so the step
    above the ramp's own slope adds up over them: an upper bound.
    """
    count = np.asarray(count, int)
    n = len(count)
    out = np.zeros((n, HORIZON))
    step = np.zeros(n)
    t95 = np.full(n, np.inf)
    unit = shape(decl['ramp'])
    above = max(0.0, decl['unit_step'] / 100 - (1 / decl['ramp'] if decl['ramp'] > 0 else 1.0))
    for i in range(n):
        start = t0 + decl['wait'] + (rng.uniform(0, decl['spread'], count[i]) if decl['spread'] > 0 else np.zeros(count[i]))
        bins = np.bincount(np.minimum(start.astype(int), HORIZON - 1), minlength=HORIZON)[:HORIZON]
        agg = np.convolve(bins, unit)[:HORIZON] / max(count[i], 1)
        out[i] = agg
        step[i] = np.max(np.diff(agg, prepend=0.0)) + above * bins.max() / max(count[i], 1)
        hit = np.nonzero(agg >= 0.95)[0]
        if len(hit):
            t95[i] = hit[0] + 1
    return out, step, t95


def run(ctx):
    I = inputs(ctx)
    n = place.draws(ctx, full=1000, quick=200)
    I.log(ctx.log(STAGE, 'inputs'))
    preds = []
    city = ctx.log(STAGE, 'substation')
    rng = place.numpy_rng(ctx, 'city')
    homes = I.draw('homes', rng, n)
    units = np.maximum(1, np.floor(homes * I.draw('adoption', rng, n) + 0.5)).astype(int)
    sun = I.draw('sun', rng, n)
    unit_w = np.minimum(I['device_power'], I['panel_dc'] * I['device_share'] * sun)
    rating_mw = units * I['device_power'] / 1e6
    out_mw = units * unit_w / 1e6
    load_mw = homes * I.draw('home_kw', rng, n) / 1000
    pickup, tau = I.draw('pickup', rng, n), I.draw('pickup_tau', rng, n) * 60
    roofs = np.floor(homes * I.draw('roof_share', rng, n)).astype(int)
    roof_mw = roofs * I.draw('rooftop', rng, n) * 0.85 * sun / 1000
    ramped = I.draw('roof_ramped', rng, n)
    unit_step = I.draw('unit_step', rng, n)

    ramp_device = I['t95_twin'] / 0.95
    fleets = {
        'A': ('this device: 305.8 s, then its ramp', {'wait': I['wait_twin'], 'spread': 0, 'ramp': ramp_device, 'unit_step': 0}),
        'B': ('spread waits, 300 to 600 s, then a 300 s ramp', {'wait': 300, 'spread': 300, 'ramp': 300, 'unit_step': 0.4}),
        'C': ('identical waits of 300 s, then a step', {'wait': 300, 'spread': 0, 'ramp': 0, 'unit_step': 100}),
        'D': ('a random delay of 300 to 600 s, then a step', {'wait': 300, 'spread': 300, 'ramp': 0, 'unit_step': 100}),
        'E': ('no wait, then a step', {'wait': 0, 'spread': 0, 'ramp': 0, 'unit_step': 100}),
        'F': ('a 300 s wait, then a 50 s ramp', {'wait': 300, 'spread': 0, 'ramp': 50, 'unit_step': 2}),
    }
    src = 'the twin: a fleet of identical units, each with its declared wait and ramp'
    t = np.arange(1, HORIZON + 1)
    curves = {}
    for key, (words, decl) in fleets.items():
        back, step, t95 = fleet(place.numpy_rng(ctx, f'fleet-{key}'), units, decl)
        if key == 'A':
            step = np.maximum(step, unit_step / 100)     # identical units move as one: the fleet's step is one unit's
        curves[key] = back
        place.predict(city, preds, f'after an outage, fleet {key} ({words}): its greatest 1 s step', step * 100,
                      '% of the fleet', 'E', src, case=key)
        place.predict(city, preds, f'after an outage, fleet {key} ({words}): its greatest 1 s step', step * rating_mw,
                      'MW', 'E', src, case=key)
        place.predict(city, preds, f'after an outage, fleet {key}: seconds until 95 % of the fleet is back',
                      np.where(np.isfinite(t95), t95, HORIZON), 's', 'E', src, case=key)

    # The rooftop systems on the same feeders: some ramp, the rest wait 300 s and step together.
    roof_step = (1 - ramped) * roof_mw
    place.predict(city, preds, 'after an outage, the rooftop systems: their step at 300 s', roof_step, 'MW', '?',
                  'the twin, from the rooftop guesses; not built to the Specification', case='rooftop')

    # The substation's load after an outage: the loads come back at once and fade; the units and rooftops come back later.
    load = load_mw[:, None] * (1 + (pickup[:, None] - 1) * np.exp(-t[None, :] / tau[:, None]))
    roof = roof_mw[:, None] * (ramped[:, None] * np.minimum(1, np.maximum(0, t[None, :] - 300) / 300) + (1 - ramped[:, None]) * (t[None, :] >= 300))
    net = load - curves['A'] * out_mw[:, None] - roof
    place.predict(city, preds, 'after an outage: the substation\'s load in the first second', net[:, 0], 'MW', '?', src)
    place.predict(city, preds, "after an outage: what the units take off the substation's load by 600 s",
                  curves['A'][:, 599] * out_mw, 'MW', 'E', src)
    place.predict(city, preds, "after an outage: the units' share of the substation's load at 600 s",
                  100 * curves['A'][:, 599] * out_mw / load[:, 599], '%', '?', src)

    # A dip in the supply that trips every unit at once, and their return with the loads still on.
    place.predict(city, preds, 'a dip that trips every unit: the step in the substation\'s load', out_mw, 'MW', 'E',
                  'the twin: every unit stops within 0.16 s (stage 9 asks what share trips)', case='dip')
    place.predict(city, preds, 'a dip that trips every unit: that step against the substation\'s load', 100 * out_mw / load_mw,
                  '%', '?', 'the twin', case='dip')
    place.predict(city, preds, 'a dip that trips every unit: seconds until 95 % of their power is back',
                  np.full(n, I['wait_twin'] + I['t95_twin']), 's', 'E', 'the twin: verdicts.txt, wait and sun', case='dip')

    # A price step. This device has no link to be sent a price, so it does not move.
    latency = I.draw('latency', rng, n)
    city.write('predict', 'a price step: this device', unit='MW', mark='K', source='devices/micro-inverter.json: no radio and no command input',
               p5=0.0, p50=0.0, p95=0.0, case='price')
    preds.append({'what': 'a price step: this device', 'p50': 0.0})
    linked = np.minimum(1.0, 1.0 / np.maximum(latency, 1.0))
    place.predict(city, preds, 'a price step: linked units with no ramp on command, acting over their latency, their greatest 1 s step', linked * out_mw, 'MW', '?',
                  'a fleet that is not this device: linked, with H2 not met', case='price')
    place.predict(city, preds, 'a price step: linked units with a 300 s ramp on command (H2), their greatest 1 s step',
                  out_mw / 300, 'MW', '?', 'a fleet that is not this device: linked, with H2 met', case='price')
    digest = common.register(ctx, STAGE, preds)

    # The device's verdicts: its declaration, then the crowd at the substation and on one transformer.
    gates = ctx.log(STAGE, 'gates')
    passed = []
    passed.append(ok(place.judge(gates, 'the wait before the unit feeds the wires (H10)', I['wait_twin'], I['wait_rule'], 's', 'higher',
                              'BC Hydro DGTIR-100 cl 4.1.9.4, Hydro-Québec E.12-07 s. 7.3, FortisAlberta DER-01 s. 4.10.4', 'K',
                              check='design check', case='declaration')))
    passed.append(ok(place.judge(gates, 'the ramp from zero to full, a straight line through the twin\'s 95 % (H1)', round(ramp_device, 1),
                              I['ramp_rule'], 's', 'higher', 'IEEE 1547 cl 4.10.3, read second-hand', 'E', check='design check', case='declaration')))
    passed.append(ok(place.judge(gates, "the unit's greatest 1 s rise after a start (H1)", float(I.hi('unit_step')), I['step_rule'],
                              '% of rating', 'lower', 'IEEE 1547 cl 4.10.3, read second-hand', 'E', check='design check', case='declaration')))
    street = np.maximum(2, np.floor(I.draw('street_units', rng, n) + 0.5)).astype(int)
    decl = fleets['A'][1]
    _, step_street, _ = fleet(place.numpy_rng(ctx, 'street-A'), street, decl)
    step_street = np.maximum(step_street, unit_step / 100)
    for where, steps in (('a substation', np.maximum(fleet(place.numpy_rng(ctx, 'sub-A'), units, decl)[1], unit_step / 100)),
                         ('one transformer', step_street)):
        share = float((steps * 100 > I['crowd_rule']).mean())
        passed.append(ok(place.judge(gates, f'the crowd at {where}: days on which the fleet steps by more than 20 % in 1 s', share, SHARE,
                                  'share of days', 'lower', "H1's 20 % applied to the fleet (a PLUGS reading)", '?', check='the check', case='crowd')))

    # The pool.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for i, case in enumerate(pool['cases']):
        d = case['declares']
        broken = []
        if d['wait'] < I['wait_rule']:
            broken.append(f"waits {d['wait']:g} s, under 300 s (H10)")
        if d['ramp'] <= 0:
            broken.append('steps to full, with no ramp (H1)' + (': a random delay does not pass' if d['spread'] > 0 else ''))
        elif d['ramp'] < I['ramp_rule']:
            broken.append(f"ramps to full in {d['ramp']:g} s, under 300 s (H1)")
        if d['unit_step'] > I['step_rule']:
            broken.append(f"a unit rises {d['unit_step']:g} % in 1 s, over 20 % (H1)")
        crowd = {}
        for where, count in (('substation', units[:200]), ('transformer', street)):
            _, steps, _ = fleet(place.numpy_rng(ctx, f'pool-{i}-{where}'), count, d)
            if d['spread'] == 0 and d['ramp'] > 0:
                steps = np.maximum(steps, d['unit_step'] / 100)
            crowd[where] = round(float((steps * 100 > I['crowd_rule'] + 1e-9).mean()), 4)
            if crowd[where] > SHARE:
                broken.append(f'the crowd on {where} steps by more than 20 % in 1 s on {crowd[where] * 100:.0f} % of days')
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(broken), 'check': 'design check and the check',
                        'why': '; '.join(broken) if broken else 'every rule holds', 'shares': crowd})
    sorted_ = place.sort_pool(ctx.log(STAGE, 'pool'), sorting, f'{path.name}: fleets, each refused when its declaration or its crowd breaks H1 or H10')

    # Essay 4's point, here for time: identical units move as one.
    notes = ctx.log(STAGE, 'models')
    a = curves['A']
    notes.write('note', 'identical waits against spread waits',
                text=f"Fleet A's units are identical, so the fleet moves as one unit: its greatest 1 s step is one unit's, "
                     f"{I.lo('unit_step'):.2f} to {I.hi('unit_step'):.2f} % of the fleet. With identical waits and a step (C) the "
                     'fleet comes back in one second. Spreading the waits (D) turns that step into a staircase that a '
                     'substation reads as a ramp, but on one transformer of 8 units each step is an eighth of the street. A '
                     'ramp (A, B) makes the spread of the waits matter little.')
    notes.write('note', 'the Specification\'s own figure', text='100 units of 800 VA on one street are 80 kVA at once without '
                'a ramp, about 0.27 kVA a second with one (spec feeder_loop). For 100 of this device: 25 kW at once, or '
                f'{100 * 250 / ramp_device / 1000:.3f} kW a second on its ramp.')
    summary = {'pool': sorted_, 'inputs': I.marks(), 'inputs_line': I.line(), 'predictions_sha256': digest,
               'why_not_yet': WHY_NOT_YET, 'check': 'the check for the crowd; a design check of each declaration',
               'counterpart': "a wire owner's substation data around real outages (Rev 3)",
               'device': {'declaration_and_crowd_passed': all(passed)}}
    return common.summary(ctx, STAGE, 'pass' if all(passed) else 'fail', sorted_['score'],
                          ['inputs', 'substation', 'gates', 'models', 'pool'], **summary)
