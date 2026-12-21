"""Stage 7, the neighbourhood: the homes on one distribution transformer, with plug-in units and rooftop systems.

One 120 V leg of a split-phase 120/240 V secondary, as PLUGS's feeder model sets it out: the far customer's voltage is
the voltage the utility holds at the transformer, plus the rise through the transformer, along the secondary and on the
far customer's service drop. Each rise is (P R + Q X) / V. A 120 V unit sits on one leg; the difference between the legs
runs on the neutral. A rooftop system is hardwired at 240 V and splits evenly between the legs. Rooftop systems are not
built to the Specification; they are on the street, so they are in the twin.

Two snapshots: a sunny low-load midday, when the units push the voltage up and power may flow back through the
transformer, and a winter evening, when the units send nothing and the loads pull the voltage down. The limits are the
far customer's: ANSI C84.1 Range A, 114 to 126 V at the service, and CSA's normal top, 125 V. The transformer's limit
is its nameplate.

What runs is the check of the stages paper: it predicts, and nothing is measured yet. Many units on one transformer when
the transformer's primary opens (an island) needs the twin's Rust rig with many inverters on one bus; that rig is being
changed by another piece of work, so this stage writes it up as the next step and does not run it.
"""
import math

import numpy as np

import common, place

STREET = place.place_file('neighbourhood')
STAGE = STREET['stage']
WHY_NOT_YET = STREET['why_not_yet']

HOMES = STREET['homes']
KFT = 304.8
ADOPTION = tuple(STREET['adoption'])
SHARE = STREET['share']['value']


def inputs(ctx):
    return place.Inputs.load('neighbourhood', ctx.device)


# ---- one street, many draws -----------------------------------------------------------------------------------------

def figure(I, name, rng, n, over):
    """A figure of the street for each draw: the stage's own input, or a pool case's number or P10/P50/P90."""
    if name in over:
        v = over[name]
        if isinstance(v, (list, tuple)):
            row = I.rows[name]
            return place.split(rng, v[0], v[1], v[2], n, row.get('low', 0.0), row.get('high'))
        return np.full(n, float(v))
    return I.draw(name, rng, n)


def draw_street(I, rng, n, over=None):
    """Every random figure of the street, drawn once, so that each adoption and each snapshot shares them."""
    over = over or {}
    f = lambda name: figure(I, name, rng, n, over)
    s = {name: f(name) for name in ('held_volts', 'held_evening', 'xfmr_kva', 'pct_z', 'xfmr_xr', 'sec_r', 'sec_x',
                                    'sec_length', 'neutral_ratio', 'drop_r', 'drop_x', 'drop_length', 'customers', 'sun',
                                    'midday_load', 'evening_load', 'load_pf', 'roof_share', 'roof_derate')}
    s['n'] = n
    s['homes'] = np.clip(np.floor(s['customers'] + 0.5), 1, HOMES).astype(int)
    s['spread'] = np.stack([I.draw('home_spread', rng, n) if 'home_spread' not in over else figure(I, 'home_spread', rng, n, over)
                            for _ in range(HOMES)], axis=1)
    s['leg'] = rng.random((n, HOMES, 2)) < I['leg_odds']                          # True: on leg a
    s['has_roof'] = rng.random((n, HOMES)) < s['roof_share'][:, None]
    s['roof_kw'] = np.stack([figure(I, 'rooftop', rng, n, over) for _ in range(HOMES)], axis=1)
    return s


def placement(s, share):
    """The feeder model's rule: share of the homes, rounded to whole homes, spread evenly from the far end."""
    homes = s['homes'][:, None]
    where = np.arange(1, HOMES + 1)[None, :]
    count = np.floor(share * homes + 0.5)
    number = np.floor(where * count / homes)
    return (where <= homes) & (number > np.floor((where - 1) * count / homes)), number, count


def street(s, I, share=0.0, units=1, unit_w=None, roof=True, evening=False, legs=None):
    """The far customer's voltage, the units' own rise and the transformer's loading, for each draw."""
    n = s['n']
    homes = s['homes'][:, None]
    where = np.arange(1, HOMES + 1)[None, :]
    here = where <= homes
    far = where == homes
    dist = np.where(here, where / homes * s['sec_length'][:, None], 0.0)
    volts = (s['held_evening'] if evening else s['held_volts'])[:, None]

    # The units: unit_w each, on the leg drawn for each, the far customer's first on leg a.
    fitted, number, count = placement(s, share)
    if unit_w is None:
        unit_w = np.minimum(I['device_power'], I['panel_dc'] * I['device_share'] * s['sun'])
    unit_w = np.asarray(unit_w, float)
    unit_w = np.broadcast_to(unit_w.reshape(-1, 1) if unit_w.ndim else unit_w, (n, 1))
    a = np.zeros((n, HOMES))
    b = np.zeros((n, HOMES))
    if not evening:
        for k in range(units):
            if legs is None:
                on_a = s['leg'][:, :, k] | (far & (k == 0))
            else:
                on_a = legs(number, count) | (far & (k == 0))
            a += np.where(fitted & on_a, unit_w, 0.0)
            b += np.where(fitted & ~on_a, unit_w, 0.0)

    # The rooftop systems, 240 V, half on each leg; the loads, half on each leg at a lagging power factor.
    roof_w = np.zeros((n, HOMES))
    if roof and not evening:
        roof_w = np.where(here & s['has_roof'], s['roof_kw'] * 1000 * s['sun'][:, None] * s['roof_derate'][:, None], 0.0)
    if evening:
        load = np.where(here, s['evening_load'][:, None] * 1000 * s['spread'], 0.0)
    else:
        load = np.where(here, s['midday_load'][:, None] * s['spread'], 0.0)
    tan = (np.sqrt(1 - s['load_pf'] * s['load_pf']) / s['load_pf'])[:, None]   # tan(acos(pf)), in plain arithmetic
    p_a = a + roof_w / 2 - load / 2
    p_b = b + roof_w / 2 - load / 2
    q = -load / 2 * tan

    z_base = 240.0 ** 2 / (s['xfmr_kva'] * 1000)
    root = np.sqrt(1 + s['xfmr_xr'] ** 2)
    r_leg = (s['pct_z'] / 100 * z_base / root / 2)[:, None]
    x_leg = (s['pct_z'] / 100 * z_base * s['xfmr_xr'] / root / 2)[:, None]
    sec_r, sec_x = (s['sec_r'] / KFT)[:, None], (s['sec_x'] / KFT)[:, None]
    drop_r, drop_x = (s['drop_r'] / KFT)[:, None], (s['drop_x'] / KFT)[:, None]
    ratio, drop = s['neutral_ratio'][:, None], s['drop_length'][:, None]

    def rise(pa, pb, qa):
        xfmr = (r_leg * pa.sum(1, keepdims=True) + x_leg * qa.sum(1, keepdims=True)) / volts
        sec = (dist * (sec_r * pa + sec_r * ratio * (pa - pb) + sec_x * qa)).sum(1, keepdims=True) / volts
        drp = (far * drop * (drop_r * pa + drop_r * ratio * (pa - pb) + drop_x * qa)).sum(1, keepdims=True) / volts
        return (xfmr + sec + drp)[:, 0]

    v_far = volts[:, 0] + rise(p_a, p_b, q)
    units_rise = rise(a, b, np.zeros_like(a))
    kva = s['xfmr_kva'] * 1000
    sum_a, sum_b, sum_q = p_a.sum(1), p_b.sum(1), q.sum(1)
    leg_a = np.sqrt(sum_a * sum_a + sum_q * sum_q)
    leg_b = np.sqrt(sum_b * sum_b + sum_q * sum_q)
    export = (p_a + p_b).sum(1)
    return {'v_far': v_far, 'units_rise': units_rise, 'loading': np.maximum(leg_a, leg_b) / (kva / 2),
            'reverse': np.maximum(export, 0) / kva, 'units': count[:, 0] * units,
            'unit_kw': (a + b).sum(1) / 1000, 'roof_kw': roof_w.sum(1) / 1000}


# ---- PLUGS's feeder model ----------------------------------------------------------------------------------------------

def alternate(number, count):
    """The feeder model's point run: leg_draw at its median of 0.5, odd kits from the far end on leg b, even on leg a."""
    return ((count - number) % 2) != 1


def feeder_point(I, share):
    """The feeder model's port-check case, each figure at its P50 (places/neighbourhood.json)."""
    c = STREET['feeder_point_case']
    s = {k: np.array([float(c[k])]) for k in ('held_volts', 'xfmr_kva', 'pct_z', 'xfmr_xr', 'sec_r', 'sec_x', 'sec_length',
                                               'neutral_ratio', 'drop_r', 'drop_x', 'drop_length', 'customers', 'sun',
                                               'midday_load', 'load_pf')}
    s.update({'n': 1, 'held_evening': np.array([float(c['held_volts'])]), 'evening_load': np.array([0.0]),
              'roof_share': np.array([0.0]), 'roof_derate': np.array([0.0])})
    s['homes'] = np.array([c['homes']])
    s['spread'] = np.ones((1, HOMES))
    s['leg'] = np.ones((1, HOMES, 2), bool)
    s['has_roof'] = np.zeros((1, HOMES), bool)
    s['roof_kw'] = np.zeros((1, HOMES))
    return street(s, I, share=share, unit_w=I['kit_800'] * 0.95, roof=False, legs=alternate)['v_far'][0]


FEEDER_POINT = tuple((pt['share'], pt['theirs']) for pt in STREET['feeder_point'])
FEEDER_RUNS = {r['share']: {'v_far': tuple(r['v_far']), 'over_125': r['over_125'], 'rise': tuple(r['rise']) if r['rise'] else None}
               for r in STREET['feeder_runs']}


def feeder_runs(I, rng, n):
    """The feeder model's own case, drawn here: 800 W kits, no rooftop systems, its ranges."""
    s = draw_street(I, rng, n, over={'customers': [6, 8, 12], 'roof_share': 0})
    s['homes'] = np.clip(np.floor(s['customers'] + 0.5), 1, HOMES).astype(int)
    out = {}
    for share in FEEDER_RUNS:
        r = street(s, I, share=share, unit_w=I['kit_800'] * s['sun'], roof=False)
        out[share] = r
    return out


# ---- the stage -----------------------------------------------------------------------------------------------------------

def gates(with_, without, evening_with, I, paired=True):
    """Each gate, for each draw: True where the draw breaks it. Paired gates count only what the units change."""
    top, bottom = I['range_a_top'], I['range_a_bottom']
    plate = I['nameplate']
    if paired:
        return {'high': (with_['v_far'] > top) & (without['v_far'] <= top),
                'loading': (with_['loading'] > plate) & (without['loading'] <= plate)}
    return {'high': with_['v_far'] > top, 'low': evening_with['v_far'] < bottom,
            'loading': (with_['loading'] > plate) | (evening_with['loading'] > plate)}


GATE_WORDS = {name: (g['words'], g['source'], g['mark']) for name, g in STREET['gates'].items()}
PAIRED = STREET['paired']


def run(ctx):
    I = inputs(ctx)
    n = place.draws(ctx, full=4000, quick=600)
    log_in = ctx.log(STAGE, 'inputs')
    I.log(log_in)
    preds = []
    nb = ctx.log(STAGE, 'street')
    src = 'the twin: the feeder model\'s linear method, with 250 W units and rooftop systems'

    s = draw_street(I, place.stream(ctx, 'street'), n)
    none = street(s, I, share=0.0)
    evening = street(s, I, evening=True)
    shares = {}
    for share in ADOPTION:
        r = street(s, I, share=share)
        pct = int(share * 100)
        place.predict(nb, preds, f'midday: the far customer, {pct} % of homes with a unit', r['v_far'], 'V', 'E', src, case=f'{pct} %')
        over = float((r['v_far'] > I['range_a_top']).mean())
        nb.write('predict', f'midday: the far customer over 126 V, {pct} % of homes with a unit', case=f'{pct} %',
                 unit='chance', mark='E', source=src, probability=over, over_125=float((r['v_far'] > I['normal_top']).mean()))
        preds.append({'what': f'midday: the far customer over 126 V, {pct} % of homes with a unit', 'probability': over})
        place.predict(nb, preds, f'midday: power back through the transformer, {pct} % of homes with a unit',
                      r['reverse'] * 100, '% of kVA', 'E', src, case=f'{pct} %')
        shares[share] = r
    two = street(s, I, share=1.0, units=2)
    place.predict(nb, preds, 'midday: the far customer, two units in every home', two['v_far'], 'V', 'E', src, case='two a home')
    place.predict(nb, preds, "midday: the units' own rise at the far customer, one in every home", shares[1.0]['units_rise'], 'V', 'E', src)
    place.predict(nb, preds, "midday: the units' own rise at the far customer, two in every home", two['units_rise'], 'V', 'E', src)
    place.predict(nb, preds, 'midday: rooftop systems on the street', none['roof_kw'], 'kW', '?', 'the twin, from the rooftop guesses')
    bare = street(s, I, share=0.0, roof=False)
    place.predict(nb, preds, "midday: the rooftop systems' own rise at the far customer", none['v_far'] - bare['v_far'], 'V', 'E', src)
    place.predict(nb, preds, 'winter evening: the far customer', evening['v_far'], 'V', 'E', src)
    place.predict(nb, preds, 'winter evening: the transformer, the more loaded leg', evening['loading'] * 100, '% of nameplate', 'E', src)
    low = float((evening['v_far'] < I['range_a_bottom']).mean())
    nb.write('predict', 'winter evening: the far customer under 114 V', unit='chance', mark='E', source=src, probability=low)
    preds.append({'what': 'winter evening: the far customer under 114 V', 'probability': low})

    # Hosting capacity: units in every home before the far customer passes 126 V, or the transformer its nameplate.
    headroom = I["range_a_top"] - none["v_far"]
    per = shares[1.0]['units_rise']
    by_volts = np.where(per > 0, np.maximum(headroom, 0) / per, np.inf)
    unit = np.minimum(I['device_power'], I['panel_dc'] * I['device_share'] * s['sun'])
    kva = s['xfmr_kva'] * 1000
    load = (s['midday_load'][:, None] * s['spread'] * (np.arange(1, HOMES + 1)[None, :] <= s['homes'][:, None])).sum(1)
    by_heat = np.maximum(kva * I['nameplate'] + load - none['roof_kw'] * 1000, 0) / (unit * s['homes'])
    hosting = np.minimum(by_volts, by_heat)
    place.predict(nb, preds, 'hosting capacity: units in every home', hosting, 'units a home', 'E', src + '; linear in the units')
    place.predict(nb, preds, 'hosting capacity: unit power on the transformer', hosting * unit * s['homes'] / 1000, 'kW', 'E', src)
    nb.write('note', 'what limits the hosting capacity',
             text=f'the voltage in {float((by_volts <= by_heat).mean()) * 100:.0f} % of draws, the transformer in the rest. '
                  'The rise is taken as linear in the units, with each home\'s units on legs drawn at even odds.')
    digest = common.register(ctx, STAGE, preds)

    # The device: one unit, then two, in every home of the default street. Paired: count only what the units change.
    judged = ctx.log(STAGE, 'gates')
    verdicts = {}
    for units, r in ((1, shares[1.0]), (2, two)):
        g = gates(r, none, None, I)
        for name, broken in g.items():
            words, source, mark = GATE_WORDS[name]
            share = float(broken.mean())
            verdicts[(units, name)] = share <= SHARE
            place.judge(judged, f'{"one unit" if units == 1 else "two units"} in every home: {PAIRED[name]}',
                        share, SHARE, 'share of days', 'lower', source, mark, check='the check', case=f'{units} a home')
    failed = [name for (units, name), ok in verdicts.items() if units == 1 and not ok]

    # The comparison with PLUGS's feeder model.
    models = ctx.log(STAGE, 'models')
    agree = []
    for share, theirs in FEEDER_POINT:
        ours = feeder_point(I, share)
        ok = bool(abs(ours - theirs) <= 0.01)
        agree.append(ok)
        models.write('compare', f'the far customer at the P50s, {int(share * 100)} % of 8 homes with an 800 W kit',
                     ours=round(float(ours), 3), theirs=theirs, unit='V', tolerance=0.01, agree=ok,
                     other=STREET['feeder_point_source'])
    runs = feeder_runs(I, place.stream(ctx, 'feeder'), place.draws(ctx, full=4000, quick=600))
    for share, theirs in FEEDER_RUNS.items():
        r = runs[share]
        ours = tuple(round(place.p(r['v_far'], q), 2) for q in (10, 50, 90))
        ok = bool(abs(ours[1] - theirs["v_far"][1]) <= 0.15)
        agree.append(ok)
        models.write('compare', f'the far customer, P10 / P50 / P90, {int(share * 100)} % of homes with an 800 W kit',
                     ours=list(ours), theirs=list(theirs['v_far']), unit='V', tolerance='0.15 V at P50', agree=ok,
                     other=STREET['feeder_runs_source'])
        over = float((r['v_far'] > I['normal_top']).mean())
        ok = bool(abs(over - theirs["over_125"]) <= 0.015)
        agree.append(ok)
        models.write('compare', f'the share of runs over 125 V, {int(share * 100)} % of homes with an 800 W kit',
                     ours=round(over, 4), theirs=theirs['over_125'], unit='share', tolerance=0.015, agree=ok,
                     other=STREET['feeder_runs_source'])
        if theirs['rise']:
            ours = tuple(round(place.p(r['units_rise'], q), 2) for q in (10, 50, 90))
            ok = bool(abs(ours[1] - theirs["rise"][1]) <= 0.10)
            agree.append(ok)
            models.write('compare', "the kits' own rise, P10 / P50 / P90, every home with an 800 W kit",
                         ours=list(ours), theirs=list(theirs['rise']), unit='V', tolerance='0.10 V at P50', agree=ok,
                         other=STREET['feeder_runs_source'])
    ratio = place.p(shares[1.0]['units_rise'], 50) / max(place.p(runs[1.0]['units_rise'], 50), 1e-9)
    models.write('note', 'this device against the feeder model\'s 800 W kit',
                 text=f"a 250 W unit in every home adds {ratio:.2f} times the rise of an 800 W kit in every home, at the "
                      f"median; the rise is linear in the watts, and 250 / (800 x 0.95) is {250 / 760:.2f}.")
    models.write('note', 'the island: the next step',
                 text="Many units islanded on one transformer, when its primary opens, needs the twin's Rust rig with "
                      'several inverters on one bus and the transformer as a source that can open (GAPS 12). That rig is '
                      'being changed by another piece of work. The next step: run 4, 8 and 16 units with a matched load, '
                      'and read how long the island lasts against the 2 s of IEEE 1547 and the 160 ms of BC Hydro DGTIR.')

    # The pool.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for i, case in enumerate(pool['cases']):
        over = dict(case['set'])
        units = int(over.pop('units', 1))
        adoption = float(over.pop('adoption', 1.0))
        cs = draw_street(I, place.stream(ctx, f'pool-{i}'), place.draws(ctx, full=2000, quick=400), over=over)
        mid = street(cs, I, share=adoption, units=units)
        eve = street(cs, I, evening=True)
        g = gates(mid, None, eve, I, paired=False)
        broken = [name for name, b in g.items() if float(b.mean()) > SHARE]
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(broken), 'check': 'the check',
                        'why': ('breaks the gate: ' + '; '.join(GATE_WORDS[b][0] for b in broken)) if broken else 'every gate holds',
                        'shares': {name: round(float(b.mean()), 4) for name, b in g.items()}})
    pool_log = ctx.log(STAGE, 'pool')
    sorted_ = place.sort_pool(pool_log, sorting, f'{path.name}: streets, each refused when its far customer or its transformer breaks a limit')

    summary = {
        'device': {'street': 'the default suburb: 50 kVA, 6 to 12 homes, rooftop systems on 0 to 30 % of homes',
                   'gates_failed': failed, 'two_a_home_failed': [name for (u, name), ok in verdicts.items() if u == 2 and not ok]},
        'pool': sorted_, 'inputs': I.marks(), 'inputs_line': I.line(),
        'models_agree': f'{sum(agree)} of {len(agree)} comparisons with plugs-models feeder',
        'predictions_sha256': digest, 'why_not_yet': WHY_NOT_YET,
        'check': 'the check: predict now, measure at Rev 2', 'counterpart': 'a street on one transformer with a wire owner (Rev 2)',
        'next_step': "the island of many units on one transformer, in the twin's Rust rig (GAPS 12)",
        'place_file': place.file_line('neighbourhood'),
    }
    return common.summary(ctx, STAGE, 'pass' if not failed else 'fail', sorted_['score'],
                          ['inputs', 'street', 'gates', 'models', 'pool'], **summary)
