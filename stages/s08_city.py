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

CITY = place.place_file('city')
STAGE = CITY['stage']
WHY_NOT_YET = CITY['why_not_yet']

HORIZON = CITY['horizon']      # seconds after the event
ok = lambda row: row['passed']
SHARE = CITY['share']['value']


def inputs(ctx):
    return place.Inputs.load('city', ctx.device)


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
        # The convolution of the starts with one unit's curve, added up start by start in order of time, so that the
        # Rattle port adds the same numbers in the same order (numpy's convolve leaves the order to its dot product).
        agg = np.zeros(HORIZON)
        for k in np.flatnonzero(bins):
            agg[k:] += bins[k] * unit[:HORIZON - k]
        agg = agg / max(count[i], 1)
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
    rng = place.stream(ctx, 'city')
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
    named = {'wait_twin': I['wait_twin'], 'device': ramp_device}
    fleets = {f['key']: (f['words'], {k: named.get(f[k], f[k]) if isinstance(f[k], str) else f[k] for k in ('wait', 'spread', 'ramp', 'unit_step')})
              for f in CITY['fleets']}
    src = 'the twin: a fleet of identical units, each with its declared wait and ramp'
    t = np.arange(1, HORIZON + 1)
    curves = {}
    for key, (words, decl) in fleets.items():
        back, step, t95 = fleet(place.stream(ctx, f'fleet-{key}'), units, decl)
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
    said = CITY['declaration_sources']
    passed.append(ok(place.judge(gates, 'the wait before the unit feeds the wires (H10)', I['wait_twin'], I['wait_rule'], 's', 'higher',
                              *said['wait'], check='design check', case='declaration')))
    passed.append(ok(place.judge(gates, 'the ramp from zero to full, a straight line through the twin\'s 95 % (H1)', round(ramp_device, 1),
                              I['ramp_rule'], 's', 'higher', *said['ramp'], check='design check', case='declaration')))
    passed.append(ok(place.judge(gates, "the unit's greatest 1 s rise after a start (H1)", float(I.hi('unit_step')), I['step_rule'],
                              '% of rating', 'lower', *said['step'], check='design check', case='declaration')))
    street = np.maximum(2, np.floor(I.draw('street_units', rng, n) + 0.5)).astype(int)
    decl = fleets['A'][1]
    _, step_street, _ = fleet(place.stream(ctx, 'street-A'), street, decl)
    step_street = np.maximum(step_street, unit_step / 100)
    for where, steps in (('a substation', np.maximum(fleet(place.stream(ctx, 'sub-A'), units, decl)[1], unit_step / 100)),
                         ('one transformer', step_street)):
        share = float((steps * 100 > I['crowd_rule']).mean())
        passed.append(ok(place.judge(gates, f"the crowd at {where}: days on which the fleet steps by more than {I['crowd_rule']:g} % in 1 s", share, SHARE,
                                  'share of days', 'lower', *said['crowd'], check='the check', case='crowd')))

    # The pool.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for i, case in enumerate(pool['cases']):
        d = case['declares']
        broken = []
        if d['wait'] < I['wait_rule']:
            broken.append(f"waits {d['wait']:g} s, under {I['wait_rule']:g} s (H10)")
        if d['ramp'] <= 0:
            broken.append('steps to full, with no ramp (H1)' + (': a random delay does not pass' if d['spread'] > 0 else ''))
        elif d['ramp'] < I['ramp_rule']:
            broken.append(f"ramps to full in {d['ramp']:g} s, under {I['ramp_rule']:g} s (H1)")
        if d['unit_step'] > I['step_rule']:
            broken.append(f"a unit rises {d['unit_step']:g} % in 1 s, over {I['step_rule']:g} % (H1)")
        crowd = {}
        for where, count in (('substation', units[:200]), ('transformer', street)):
            _, steps, _ = fleet(place.stream(ctx, f'pool-{i}-{where}'), count, d)
            if d['spread'] == 0 and d['ramp'] > 0:
                steps = np.maximum(steps, d['unit_step'] / 100)
            crowd[where] = round(float((steps * 100 > I['crowd_rule'] + 1e-9).mean()), 4)
            if crowd[where] > SHARE:
                broken.append(f"the crowd on {where} steps by more than {I['crowd_rule']:g} % in 1 s on {crowd[where] * 100:.0f} % of days")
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
               'device': {'declaration_and_crowd_passed': all(passed)}, 'place_file': place.file_line('city')}
    return common.summary(ctx, STAGE, 'pass' if all(passed) else 'fail', sorted_['score'],
                          ['inputs', 'substation', 'gates', 'models', 'pool'], **summary)
