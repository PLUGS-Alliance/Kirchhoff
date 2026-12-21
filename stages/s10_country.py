"""Stage 10, the country: what the fleet is made of when it is thrown away, and what it makes while it runs.

For materials the country is the main rung (the stages paper). The device's materials file gives the grams of each
substance and metal in one unit, the place in the unit it sits in, and the recycling stream each place goes to. Times
the units sold in a year, and once the fleet is steady the units retired in a year are the units sold a lifetime ago:
tonnes of e-waste a year in each stream, and kilograms a year of each mineral on Canada's critical minerals list. For
energy, a year's output for each kW of panel in 20 Canadian cities (Specification merit M3), times the units in use,
beside Canada's generation.

What runs is a design check of the materials file, then the check of the stages paper: national records of waste and
generation, as they appear, against these figures. No national record of e-waste by stream or of minerals in it was
found; the check waits on one.
"""
import copy, csv, json, pathlib

import numpy as np

import common, place

STAGE = {'n': 10, 'name': 'country', 'title': 'The country',
         'physical': "Rev 3: national records of waste, minerals and generation (Statistics Canada), beside the fleet's own count",
         'rev': 'Rev 0, digital'}

WHY_NOT_YET = ('The physical half needs a count of units sold and retired in Canada, a recycler\'s weigh tickets by stream '
               'for retired units, and the national tables: Statistics Canada 25-10-0015-01 for generation (found), and a '
               'national record of e-waste by stream and of minerals in it (not found). Rev 3.')

YIELDS = pathlib.Path('/home/david/projects/plugs-models/models/household/yields.csv')
MATERIALS = common.ROOT / 'results' / 'micro-inverter' / 'materials.json'
TOL = 0.005


def inputs(ctx, mat):
    d = ctx.device
    num = lambda text: float(text.split()[0])
    I = place.Inputs()
    I.fixed('materials', 'results/micro-inverter/materials.json', '', 'E',
            f"the twin's materials file: {mat['mass']} g; by grams {mat['sure']['K'] * 100:.1f} % K, {mat['sure']['E'] * 100:.1f} % E, {mat['sure']['?'] * 100:.1f} % ?")
    I.fixed('device_power', num(d['rating']['power'][0]), 'W', 'K', 'devices/micro-inverter.json, rating.power')
    I.fixed('panel_kw', round(num(d['panel']['best_voltage'][0]) * num(d['panel']['best_current'][0]) / 1000, 4), 'kW', 'K', 'devices/micro-inverter.json, panel')
    I.fixed('device_share', 0.932, 'share', 'E', 'GAPS.md, closed gap 13: 93.2 % on the weighted mean, from the twin')
    I.fixed('calculator_share', 0.96, 'share', 'E', "the solar calculator's own inverter, 96 % (plugs-models models/heat/NOTES.md)")
    I.fixed('yields', 'plugs-models models/household/yields.csv', '', 'E',
            'kWh a year for an 800 W kit on 960 W of upright south panels in 20 cities: solar-calculator fc583a8, PVWatts v8, NSRDB typical year (K there; E here, for another inverter and panel)')
    I.range('sold', 3000, 30000, 300000, 'units a year', '?', 'a guess: units of this device sold in Canada in a year, once sales are steady')
    I.range('life', 10, 15, 25, 'years', '?', "a guess; plugs-models household.rk holds 9.6 .. 15 .. 23.6 years for a kit", low=3)
    I.range('reach', 0.3, 0.6, 0.9, 'share', '?', 'a guess: the share of retired units that reach a recycler at all', high=1.0)
    I.fixed('ewaste', 774e6, 'kg a year', 'E', "Canada's e-waste in 2022, 20.2 kg a person: a secondary table (mappr) citing the Global E-waste Monitor 2024; partial")
    I.range('generation', 600, 625, 650, 'TWh a year', 'E', "Canada's generation: Statistics Canada table 25-10-0015-01, as the stages paper cites it")
    return I


def yields(I):
    rows = list(csv.DictReader(YIELDS.open()))
    per_kw = {r['name']: float(r['kwh_800']) / 0.96 for r in rows}        # kWh a year for each kW of DC panel
    return per_kw


# ---- the design check of a materials file -----------------------------------------------------------------------------

def check_file(m):
    """Every break in a materials file: (gate, words). An empty list is a file the country can multiply."""
    broken = []
    mass = m['mass']
    near = lambda a, b: abs(a - b) <= TOL * max(abs(b), 1e-9)
    for name, total in (('rows', sum(r['grams'] for r in m['rows'])), ('places', sum(v['grams'] for v in m['places'].values())),
                        ('substances', sum(v['grams'] for v in m['stuffs'].values()))):
        if not near(total, mass):
            broken.append(('mass', f'the {name} add up to {total:.1f} g, not the mass of {mass:g} g'))
    for group in ('metals', 'places', 'stuffs'):
        for name, v in m[group].items():
            if 'least' in v and not v['least'] <= v['grams'] <= v['most']:
                broken.append(('range', f'{name}: least {v["least"]:g}, grams {v["grams"]:g}, most {v["most"]:g} are out of order'))
    stream = m['stream']
    streamed = sum(v['grams'] for v in m['places'].values() if v.get('stream')) / mass
    if not 0 <= stream['share'] <= stream['if_it_opens'] <= 1 or not near(stream['if_it_opens'], streamed):
        broken.append(('stream', f"the share with a stream, {stream['share']:g}, is not a share of the {streamed:.4f} whose places have a stream"))
    for name, lst in m['critical'].items():
        missing = [x for x in lst['metals'] if x not in m['metals']]
        if missing:
            broken.append(('list', f"{name} names {', '.join(missing)}, which the file does not hold"))
        total = sum(m['metals'][x]['grams'] for x in lst['metals'] if x in m['metals'])
        if not near(total, lst['grams']):
            broken.append(('list', f"{name} says {lst['grams']:g} g; its metals add up to {total:.2f} g"))
    per = m['per']
    for name, g in per['grams_per_watt'].items():
        # The file rounds grams a watt to 6 places: half of 1e-6 g a watt, times the watts, is rounding, not a break.
        if name in m['metals'] and abs(g * per['watts'] - m['metals'][name]['grams']) > TOL * m['metals'][name]['grams'] + 0.5e-6 * per['watts']:
            broken.append(('per watt', f"{name}: {g:g} g a watt times {per['watts']:g} W is not its {m['metals'][name]['grams']:g} g"))
    return broken


def planted(base, change):
    m = copy.deepcopy(base)
    if 'file' in change:
        return json.loads((common.ROOT / change['file']).read_text())
    if 'row_times' in change:
        i, k = change['row_times']
        m['rows'][i]['grams'] *= k
    if 'set' in change:
        a, b, v = change['set']
        m[a][b] = v
    if 'swap_least_most' in change:
        v = m['metals'][change['swap_least_most']]
        v['least'], v['most'] = v['most'], v['least']
    if 'list_plus' in change:
        name, g = change['list_plus']
        m['critical'][name]['grams'] += g
    if 'list_add' in change:
        name, metal = change['list_add']
        m['critical'][name]['metals'].append(metal)
    if 'per_watt_times' in change:
        name, k = change['per_watt_times']
        m['per']['grams_per_watt'][name] *= k
    if change.get('reverse_rows'):
        m['rows'] = m['rows'][::-1]
    if 'scale' in change:
        k = change['scale']
        m['mass'] *= k
        for r in m['rows']:
            r['grams'] *= k
        for group in ('metals', 'places', 'stuffs'):
            for v in m[group].values():
                for key in ('grams', 'least', 'most'):
                    if key in v:
                        v[key] *= k
        for lst in m['critical'].values():
            lst['grams'] *= k
        for name in m['per']['grams_per_watt']:     # written afresh, as the twin writes it: to 6 places
            m['per']['grams_per_watt'][name] = round(m['metals'][name]['grams'] / m['per']['watts'], 6)
    return m


# ---- the stage -----------------------------------------------------------------------------------------------------------

def run(ctx):
    mat = json.loads(MATERIALS.read_text())
    I = inputs(ctx, mat)
    n = place.draws(ctx, full=4000, quick=600)
    I.log(ctx.log(STAGE, 'inputs'))
    preds = []
    log = ctx.log(STAGE, 'country')
    rng = place.numpy_rng(ctx, 'country')

    # The file first: the country multiplies only a file that adds up.
    gates = ctx.log(STAGE, 'gates')
    broken = check_file(mat)
    gates.write('verdict', 'the materials file adds up before the country multiplies it', case='materials.json', passed=not broken,
                why='; '.join(w for _, w in broken) or 'rows, places and substances add up to the mass; every range in order; every list adds up',
                check='design check', limit_source='arithmetic', limit_mark='K')

    sold = I.draw('sold', rng, n)
    life = I.draw('life', rng, n)
    reach = I.draw('reach', rng, n)
    src = 'the twin: grams from materials.json, times the units retired a year, which in a steady fleet are the units sold a year'
    place.predict(log, preds, 'units retired a year, once the fleet is steady', sold, 'units', '?', 'equal to the units sold a year')
    place.predict(log, preds, 'units in use, once the fleet is steady', sold * life, 'units', '?', 'units sold a year times the life')

    # Tonnes a year in each stream, from each place's grams (least .. grams .. most read as P10 .. P50 .. P90).
    total = np.zeros(n)
    for name, v in mat['places'].items():
        g = place.split(rng, v['least'], v['grams'], v['most'], n, low=0.0)
        t = g * sold / 1e6
        total += t
        place.predict(log, preds, f"e-waste a year: the {name}, to {v['stream'] or 'no stream'}", t, 't', 'E', src, case=name)
    place.predict(log, preds, 'e-waste a year: the whole unit', total, 't', 'E', src)
    place.predict(log, preds, 'e-waste a year: with a stream and reaching a recycler', total * mat['stream']['share'] * reach, 't', '?', src)
    place.predict(log, preds, "e-waste a year: against Canada's e-waste of 2022", 100 * total * 1000 / I['ewaste'], '%', '?',
                  src + "; Canada's figure is second-hand")

    # Kilograms a year of each metal on Canada's list of critical minerals.
    canada = mat['critical']['canada']
    kg_list = np.zeros(n)
    for metal in canada['metals']:
        v = mat['metals'][metal]
        if v['grams'] <= 0:
            continue
        g = place.split(rng, v['least'], v['grams'], v['most'], n, low=0.0) if v['most'] > v['least'] else np.full(n, v['grams'])
        kg = g * sold / 1000
        kg_list += kg
        mark = max(v['marks'], key=v['marks'].get) if v.get('marks') else 'E'
        place.predict(log, preds, f'{metal} a year, on Canada\'s critical minerals list', kg, 'kg', mark if mark in place.MARKS else 'E', src, case=metal)
    place.predict(log, preds, "all of Canada's critical minerals in the units retired a year", kg_list, 'kg', 'E', src)
    for metal in [m for m, v in mat['metals'].items() if 'canada' not in v.get('lists', []) and v['grams'] > 0]:
        v = mat['metals'][metal]
        kg = np.full(n, v['grams']) * sold / 1000
        place.predict(log, preds, f'{metal} a year, on no Canadian list', kg, 'kg', 'E', src, case=metal)

    # Energy: kWh a year for each kW of panel (M3), times the panel of each unit in use, beside Canada's generation.
    per_kw = yields(I)
    cities = np.array(list(per_kw.values()))
    m3 = cities * I['device_share'] / I['calculator_share']
    log.write('predict', 'merit M3: kWh a year for each kW of panel, by city', unit='kWh/kW', mark='E',
              source='yields.csv, 800 W kit, upright south, times 0.932 / 0.96', cities={k: round(x * I['device_share'] / I['calculator_share'], 1) for k, x in per_kw.items()},
              p5=float(np.percentile(m3, 5)), p50=float(np.percentile(m3, 50)), p95=float(np.percentile(m3, 95)))
    preds.append({'what': 'merit M3: kWh a year for each kW of panel, by city', 'p50': float(np.percentile(m3, 50))})
    unit_kwh = rng.choice(m3, n) * I['panel_kw']
    place.predict(log, preds, 'one unit: kWh a year, in a city drawn from the 20', unit_kwh, 'kWh', 'E', 'yields.csv; clipping at 250 W left out')
    twh = unit_kwh * sold * life / 1e9
    place.predict(log, preds, 'the fleet in use: TWh a year', twh, 'TWh', '?', 'units in use times one unit\'s year')
    place.predict(log, preds, "the fleet in use: against Canada's generation", 100 * twh / I.draw('generation', rng, n), '%', '?',
                  "Statistics Canada 25-10-0015-01, as the stages paper cites it")
    digest = common.register(ctx, STAGE, preds)

    # The pool: materials files, sound and broken.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for case in pool['cases']:
        found = check_file(planted(mat, case['change']))
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(found), 'check': 'design check',
                        'why': '; '.join(w for _, w in found) if found else 'the file adds up'})
    sorted_ = place.sort_pool(ctx.log(STAGE, 'pool'), sorting, f'{path.name}: materials files, each refused when it does not add up')

    models = ctx.log(STAGE, 'models')
    models.write('compare', "the file's own fleet of a million units: tonnes of copper", ours=round(mat['metals']['copper']['grams'] * 1e6 / 1e6, 3),
                 theirs=mat['fleet']['tonnes']['copper'], unit='t', tolerance=0.001,
                 agree=bool(abs(mat['metals']['copper']['grams'] - mat['fleet']['tonnes']['copper']) <= 0.001),
                 other='results/micro-inverter/materials.json, fleet')
    models.write('note', 'the rooftop systems', text='Hardwired rooftop systems, not built to the Specification, carry their own '
                 'inverters and are retired on their own clock. Their materials are not in this twin; a rooftop materials file '
                 'would join here as a second fleet.')
    summary = {'materials_file': {'passed': not broken, 'breaks': [w for _, w in broken]}, 'pool': sorted_,
               'inputs': I.marks(), 'inputs_line': I.line(), 'predictions_sha256': digest, 'why_not_yet': WHY_NOT_YET,
               'check': 'design check of the materials file; the check against national records, as they appear',
               'counterpart': 'national records of waste, minerals and generation (Rev 3)'}
    return common.summary(ctx, STAGE, 'pass' if not broken else 'fail', sorted_['score'], ['inputs', 'country', 'gates', 'models', 'pool'], **summary)
