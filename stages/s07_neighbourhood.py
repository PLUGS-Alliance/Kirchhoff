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

STAGE = {'n': 7, 'name': 'neighbourhood', 'title': 'The neighbourhood',
         'physical': 'Rev 2: a street of homes on one transformer, with a wire owner metering the transformer and the far customer',
         'rev': 'Rev 0, digital'}

WHY_NOT_YET = ('The physical half needs a wire owner and one transformer: meters at the transformer and at the far '
               "customer's service, the units in some homes on that street, and a year of 1-minute data. The island case "
               "needs the twin's Rust rig with many inverters on one bus (GAPS 12), then a test station with 4 or more "
               'units on one isolated transformer.')

HOMES = 16
KFT = 304.8
ADOPTION = (0.0, 0.25, 0.5, 0.75, 1.0)
SHARE = 0.05


def inputs(ctx):
    d = ctx.device
    num = lambda text: float(text.split()[0])
    I = place.Inputs()
    feeder = 'plugs-models models/feeder/feeder.rk'
    I.fixed('device_power', num(d['rating']['power'][0]), 'W', 'K', 'devices/micro-inverter.json, rating.power')
    I.fixed('panel_dc', round(num(d['panel']['best_voltage'][0]) * num(d['panel']['best_current'][0]), 1), 'W', 'K',
            "devices/micro-inverter.json, panel: the panel maker's sheet")
    I.fixed('device_share', 0.932, 'share', 'E', 'GAPS.md, closed gap 13: 93.2 % on the weighted mean, from the twin')
    I.fixed('range_a_top', 126, 'V', 'E', 'ANSI C84.1 Range A, service voltage, 120 V base; the standard not opened, the figure widely cited')
    I.fixed('range_a_bottom', 114, 'V', 'E', 'ANSI C84.1 Range A, service voltage, 120 V base; the standard not opened, the figure widely cited')
    I.fixed('normal_top', 125, 'V', 'K', f'{feeder} normal_top: CAN3-C235-83 via BC Hydro DS-ES55 Q2-03, p. 1')
    I.fixed('nameplate', 1.0, 'of kVA', 'E', "the transformer's nameplate; a wire owner may run it hotter for an hour (stage 5 paper, GR-05)")
    I.range('held_volts', 120, 122, 124, 'V', '?', f'{feeder} held_volts at midday (A)')
    I.range('held_evening', 118, 120, 122, 'V', '?', 'a guess: the transformer held a little lower under the evening peak')
    I.fixed('xfmr_kva', 50, 'kVA', '?', f'{feeder} xfmr_kva, the default case (A)')
    I.range('pct_z', 1.5, 2.2, 3.0, '%', 'E', f'{feeder} pct_z: RESA Power LT4737, TVA (Johns 2013), EPRI OpenDSS')
    I.range('xfmr_xr', 0.9, 1.5, 2.5, 'ratio', '?', f'{feeder} xfmr_xr (A)')
    I.fixed('sec_r', 0.0874, 'ohm/kft', 'E', f'{feeder} sec_r: Southwire SPEC 83223, 4/0 Al, warmed to 35 degC')
    I.fixed('sec_x', 0.041, 'ohm/kft', 'K', f'{feeder} sec_x: Southwire SPEC 83223')
    I.range('sec_length', 30, 45, 60, 'm', '?', f'{feeder} sec_length (A)')
    I.range('neutral_ratio', 1.3, 1.6, 1.9, 'ratio', 'E', f'{feeder} neutral_ratio: reduced-neutral triplex, 6201 alloy')
    I.fixed('drop_r', 0.1737, 'ohm/kft', 'E', f'{feeder} drop_r: Southwire SPEC 83223, 1/0 Al, warmed to 35 degC')
    I.fixed('drop_x', 0.044, 'ohm/kft', 'K', f'{feeder} drop_x: Southwire SPEC 83223')
    I.range('drop_length', 15, 25, 40, 'm', '?', f'{feeder} drop_length (A)')
    I.range('customers', 6, 8, 12, 'homes', '?', f'{feeder} customers (A); the stage keeps 6 to 12', low=6, high=12)
    I.fixed('leg_odds', 0.5, 'chance', '?', f"{feeder} leg_draw: each unit lands on either leg at even odds (A); the far customer's first unit is on the leg watched")
    I.range('sun', 0.85, 0.95, 0.99, 'share', '?', f'{feeder} sun: the hour as a share of full output, clear midday (A)', high=1.0)
    I.range('midday_load', 150, 400, 1000, 'W', '?', f'{feeder} midday_load (A)')
    I.range('evening_load', 1.5, 2.5, 4.0, 'kW', '?', "a guess: a home's share of the street's winter evening peak, after diversity")
    I.range('home_spread', 0.64, 1, 1.57, 'ratio', '?', f'{feeder} home_spread: each home against the street (A)')
    I.range('load_pf', 0.9, 0.95, 0.98, 'share', '?', f'{feeder} load_pf (A)', high=1.0)
    I.range('roof_share', 0, 0.10, 0.30, 'share of homes', '?', 'a guess: homes on the street with a hardwired rooftop system', high=1.0)
    I.range('rooftop', 4, 7, 10, 'kW', '?', 'a guess: the DC size of a rooftop system')
    I.range('roof_derate', 0.75, 0.85, 0.9, 'share', '?', "a guess: a rooftop system's AC at clear midday over its DC size")
    I.fixed('units', 1, 'a home', '?', 'a choice: one unit at every home that has one; two is also run')
    I.fixed('kit_800', 800, 'W', 'K', f'{feeder} kit_w: the feeder model\'s kit, for the comparison only')
    return I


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
    tan = np.tan(np.arccos(s['load_pf']))[:, None]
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
    leg_a = np.hypot(p_a.sum(1), q.sum(1))
    leg_b = np.hypot(p_b.sum(1), q.sum(1))
    export = (p_a + p_b).sum(1)
    return {'v_far': v_far, 'units_rise': units_rise, 'loading': np.maximum(leg_a, leg_b) / (kva / 2),
            'reverse': np.maximum(export, 0) / kva, 'units': count[:, 0] * units,
            'unit_kw': (a + b).sum(1) / 1000, 'roof_kw': roof_w.sum(1) / 1000}


# ---- PLUGS's feeder model ----------------------------------------------------------------------------------------------

def alternate(number, count):
    """The feeder model's point run: leg_draw at its median of 0.5, odd kits from the far end on leg b, even on leg a."""
    return ((count - number) % 2) != 1


def feeder_point(I, share):
    s = {'n': 1, 'held_volts': np.array([122.0]), 'held_evening': np.array([122.0]), 'xfmr_kva': np.array([50.0]),
         'pct_z': np.array([2.2]), 'xfmr_xr': np.array([1.5]), 'sec_r': np.array([0.0874]), 'sec_x': np.array([0.041]),
         'sec_length': np.array([45.0]), 'neutral_ratio': np.array([1.6]), 'drop_r': np.array([0.1737]),
         'drop_x': np.array([0.044]), 'drop_length': np.array([25.0]), 'customers': np.array([8.0]),
         'sun': np.array([0.95]), 'midday_load': np.array([400.0]), 'evening_load': np.array([0.0]),
         'load_pf': np.array([0.95]), 'roof_share': np.array([0.0]), 'roof_derate': np.array([0.0])}
    s['homes'] = np.array([8])
    s['spread'] = np.ones((1, HOMES))
    s['leg'] = np.ones((1, HOMES, 2), bool)
    s['has_roof'] = np.zeros((1, HOMES), bool)
    s['roof_kw'] = np.zeros((1, HOMES))
    return street(s, I, share=share, unit_w=I['kit_800'] * 0.95, roof=False, legs=alternate)['v_far'][0]


FEEDER_POINT = ((1.0, 122.398), (0.5, 122.230), (0.0, 121.727))
FEEDER_RUNS = {   # 2,000 runs, seed 7, Reckon 1.0.0: plugs-models models/feeder/NOTES.md, First reads
    0.0: {'v_far': (119.48, 121.57, 123.55), 'over_125': 0.0255, 'rise': None},
    1.0: {'v_far': (120.27, 122.36, 124.42), 'over_125': 0.0545, 'rise': (0.35, 0.75, 1.29)},
}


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


GATE_WORDS = {
    'high': ('the far customer stays at or under 126 V at midday', 'ANSI C84.1 Range A', 'E'),
    'low': ('the far customer stays at or over 114 V on a winter evening', 'ANSI C84.1 Range A', 'E'),
    'loading': ("the transformer stays inside its nameplate", "the transformer's nameplate (GR-05)", 'E'),
}


PAIRED = {'high': 'the units put the far customer over 126 V at midday, where it was not without them',
          'loading': 'the units put the transformer past its nameplate, where it was not without them'}


def run(ctx):
    I = inputs(ctx)
    n = place.draws(ctx, full=4000, quick=600)
    log_in = ctx.log(STAGE, 'inputs')
    I.log(log_in)
    preds = []
    nb = ctx.log(STAGE, 'street')
    src = 'the twin: the feeder model\'s linear method, with 250 W units and rooftop systems'

    s = draw_street(I, place.numpy_rng(ctx, 'street'), n)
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
                     other='plugs-models models/feeder/NOTES.md, port-check, hand calculation (E)')
    runs = feeder_runs(I, place.numpy_rng(ctx, 'feeder'), place.draws(ctx, full=4000, quick=600))
    for share, theirs in FEEDER_RUNS.items():
        r = runs[share]
        ours = tuple(round(place.p(r['v_far'], q), 2) for q in (10, 50, 90))
        ok = bool(abs(ours[1] - theirs["v_far"][1]) <= 0.15)
        agree.append(ok)
        models.write('compare', f'the far customer, P10 / P50 / P90, {int(share * 100)} % of homes with an 800 W kit',
                     ours=list(ours), theirs=list(theirs['v_far']), unit='V', tolerance='0.15 V at P50', agree=ok,
                     other='plugs-models models/feeder/NOTES.md, First reads, 2,000 runs, seed 7')
        over = float((r['v_far'] > I['normal_top']).mean())
        ok = bool(abs(over - theirs["over_125"]) <= 0.015)
        agree.append(ok)
        models.write('compare', f'the share of runs over 125 V, {int(share * 100)} % of homes with an 800 W kit',
                     ours=round(over, 4), theirs=theirs['over_125'], unit='share', tolerance=0.015, agree=ok,
                     other='plugs-models models/feeder/NOTES.md, First reads, 2,000 runs, seed 7')
        if theirs['rise']:
            ours = tuple(round(place.p(r['units_rise'], q), 2) for q in (10, 50, 90))
            ok = bool(abs(ours[1] - theirs["rise"][1]) <= 0.10)
            agree.append(ok)
            models.write('compare', "the kits' own rise, P10 / P50 / P90, every home with an 800 W kit",
                         ours=list(ours), theirs=list(theirs['rise']), unit='V', tolerance='0.10 V at P50', agree=ok,
                         other='plugs-models models/feeder/NOTES.md, First reads, 2,000 runs, seed 7')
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
        cs = draw_street(I, place.numpy_rng(ctx, f'pool-{i}'), place.draws(ctx, full=2000, quick=400), over=over)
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
    }
    return common.summary(ctx, STAGE, 'pass' if not failed else 'fail', sorted_['score'],
                          ['inputs', 'street', 'gates', 'models', 'pool'], **summary)
