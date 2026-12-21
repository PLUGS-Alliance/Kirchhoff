"""Stage 6, the house: the device plugged into a house's branch circuits, beside the loads of a day.

A plug-in inverter adds its current downstream of the breaker. The breaker sees the load less the inverter, and the
wire between the inverter's outlet and the loads past it carries the whole load. So the breaker can miss a branch that
load and inverter overload together. This stage runs one house through a clear heating-season day, minute by minute:
the current in each segment of each branch, each conductor's temperature, the voltage at the outlet, the energy, and
the events (a breaker that opens, the inverter's own trips). The limits come from whoever is harmed: the Code's rating
of the wire, the insulation's rating, CSA's voltage range. None is the device's own figure.

What runs is the check of the stages paper: it predicts now, and the physical half measures later. The gauge gate is a
design check: it reads the branch's breaker and wire only. The house is the stage 5 paper's first slice, a 1960s
Calgary bungalow on a 100 A service, built by hand.
"""
import json, math

import numpy as np

import common, place

HOUSE = place.place_file('house')
STAGE = HOUSE['stage']
WHY_NOT_YET = HOUSE['why_not_yet']

MINUTES = 1440
HOURS = (np.arange(MINUTES) + 0.5) / 60.0
KFT = 304.8  # metres in 1000 ft

# The heat model's sun, the Code's ratings, the house and the gates: facts, in places/house.json.
SUN_H = HOUSE['sun']['hours']
SUN_V = HOUSE['sun']['share']
AMPACITY = {int(k): v for k, v in HOUSE['ampacity']['by_awg'].items()}


def inputs(ctx):
    return place.Inputs.load('house', ctx.device)


def bungalow():
    """The house of the stage 5 paper's first slice, a fresh copy each time. The device goes on the outdoor
    receptacle, which shares its branch with the dining room: a receptacle of its own on a shared circuit, which the
    stage 5 paper counts as an allowed placement."""
    return json.loads(json.dumps(HOUSE['branches']))


# ---- draws -------------------------------------------------------------------------------------------------------

def value(spec, I, rng, n):
    """A figure of a branch: an input's name, a number, or [lo, mid, hi] from a pool case."""
    if spec is None:
        return None
    if isinstance(spec, str):
        return I.draw(spec, rng, n)
    if isinstance(spec, (list, tuple)):
        lo, mid, hi = spec
        return np.full(n, float(mid)) if lo == hi else place.split(rng, lo, mid, hi, n)
    return np.full(n, float(spec))


def profile(load, I, rng, n):
    """Watts of one load, each minute of the day, for each draw."""
    watts = value(load['W'], I, rng, n)
    kind = load['kind']
    h = HOURS[None, :]
    if kind == 'steady':
        on = np.ones((n, MINUTES), bool)
    elif kind == 'window':
        on = np.zeros((n, MINUTES), bool)
        for a, b in load['windows']:
            on |= (h >= a) & (h < b)
    elif kind == 'block':
        start = value(load['from'], I, rng, n)[:, None]
        length = value(load['for'], I, rng, n)[:, None]
        if load.get('for_unit') == 'min':
            length = length / 60.0
        on = (h >= start) & (h < start + length)
    elif kind == 'cycle':
        duty = value(load['duty'], I, rng, n)[:, None]
        period = load['period']
        phase = rng.uniform(0, period, n)[:, None]
        on = ((np.arange(MINUTES)[None, :] + phase) % period) < duty * period
    elif kind == 'uses':
        count = np.rint(value(load['uses'], I, rng, n)).astype(int)
        on = np.zeros((n, MINUTES), bool)
        windows = load['windows']
        for k in range(int(count.max(initial=0))):
            which = rng.integers(0, len(windows), n)
            a = np.array([windows[w][0] for w in which])
            b = np.array([windows[w][1] for w in which])
            start = (rng.uniform(0, 1, n) * (b - a) + a)[:, None]
            on |= (k < count)[:, None] & (h >= start) & (h < start + load['minutes'] / 60.0)
    else:
        raise SystemExit(f'a load of an unknown kind: {kind}')
    if 'chance' in load:
        chance = load['chance'] if isinstance(load['chance'], (int, float)) else I[load['chance']]
        on &= (rng.random(n) < chance)[:, None]
    return watts[:, None] * on


def sun_share():
    return place.interp(HOURS, SUN_H, SUN_V)


def draw_branch(branch, I, rng, n, kit=None, service=None, rooftop=False, sun=True, window=(10, 15)):
    """Every random figure of one branch, drawn once, so that a run with the device and one without share them."""
    legs = 2 if branch['wiring'] == 'shared neutral' else 1
    lengths = np.stack([value(s, I, rng, n) for s in branch['segments']], axis=1)
    volts = value(service, I, rng, n) if service is not None else I.draw('service_volts', rng, n)
    loads = []
    for load in branch['loads']:
        pf = value(load.get('pf', 1.0 if not sun else 'load_pf'), I, rng, n)
        loads.append({'at': load['at'], 'leg': load.get('leg', 1), 'W': profile(load, I, rng, n), 'pf': pf})
    out = {'legs': legs, 'lengths': lengths, 'volts': volts, 'loads': loads, 'n': n,
           'rth': I.draw('cable_rth', rng, n), 'tau': I.draw('cable_tau', rng, n), 'wall': I.draw('wall_air', rng, n)}
    if kit is not None:
        if sun:
            haze = I.draw('haze', rng, n)
            power = kit.get('power', I['device_power'])
            ac = np.minimum(power, kit.get('panel', I['panel_dc']) * sun_share()[None, :] * haze[:, None] * I['device_share'] / I['calculator_share'])
            amps = ac / volts[:, None]
        else:
            hours = (HOURS >= window[0]) & (HOURS < window[1])
            amps = np.where(hours[None, :], kit.get('current', I['device_current']), 0.0) * np.ones((n, 1))
            ac = amps * volts[:, None]
        out['kit'] = {'at': kit['at'], 'leg': kit.get('leg', 1), 'amps': amps, 'W': ac}
    if rooftop:
        size = I.draw('rooftop', rng, n) * 1000
        haze = I.draw('haze', rng, n)
        roof_w = size[:, None] * 0.8 * (sun_share() / max(SUN_V))[None, :] * haze[:, None]
        r = I['drop_r'] / KFT * I.draw('drop_length', rng, n)
        out['roof_rise'] = r[:, None] * roof_w / 240.0
    return out



# ---- the circuit, the breaker and the heat -------------------------------------------------------------------------

def mag(z):
    """|z| as sqrt(re^2 + im^2), in that order, so that the Rattle port gets the same bits. numpy's own abs of a
    complex number scales by the larger part and fuses a multiply-add where the processor has one."""
    return np.sqrt(z.real * z.real + z.imag * z.imag)


def solve(branch, drawn, I, device=True):
    """One branch over the day: currents in each conductor, the breaker, temperatures, the outlet's voltage."""
    n, legs = drawn['n'], drawn['legs']
    m = drawn['lengths'].shape[1]
    v = drawn['volts'][:, None]
    inject = np.zeros((legs, m, n, MINUTES), complex)
    for load in drawn['loads']:
        pf = np.clip(load['pf'], 0.5, 1.0)[:, None]
        amps = load['W'] / (v * pf)
        # The current at the lagging angle acos(pf): I pf - j I sqrt(1 - pf^2), without a cosine or a sine, so that
        # every language gets the same bits.
        spot = inject[load['leg'] - 1, load['at'] - 1]
        spot.real += amps * pf
        spot.imag -= amps * np.sqrt(1 - pf * pf)
    kit = drawn.get('kit') if device else None
    if kit is not None:
        inject[kit['leg'] - 1, kit['at'] - 1] -= kit['amps']
    seg = np.flip(np.cumsum(np.flip(inject, axis=1), axis=1), axis=1)   # seg[leg, s]: what flows past segment s

    # The breaker: a thermal element that heats towards (I / rating)^2 and opens at 1.25^2 (heat.rk).
    rating = branch['breaker']
    decay = math.exp(-1.0 / I['breaker_tau'])
    seen = mag(seg[:, 0])                                             # (legs, n, T)
    heat = np.zeros((legs, n))
    tripped_at = np.full(n, MINUTES)
    for t in range(MINUTES):
        target = (seen[:, :, t] / rating) ** 2
        heat = target + (heat - target) * decay
        newly = (heat > I['breaker_trip'] ** 2).any(axis=0) & (tripped_at == MINUTES)
        tripped_at[newly] = t
    live = np.arange(MINUTES)[None, :] < tripped_at[:, None]           # (n, T)
    if legs == 1:
        raw = [[mag(seg[0, s])] for s in range(m)]
    else:
        raw = [[mag(seg[0, s]), mag(seg[1, s]), mag(seg[0, s] - seg[1, s])] for s in range(m)]
    seg = seg * live[None, None]

    # The conductors in each segment: the phase, or two phases and their shared neutral.
    if legs == 1:
        conductors = [[mag(seg[0, s]), mag(seg[0, s])] for s in range(m)]
    else:
        conductors = [[mag(seg[0, s]), mag(seg[1, s]), mag(seg[0, s] - seg[1, s])] for s in range(m)]
    sq = np.stack([sum(c ** 2 for c in conds) for conds in conductors])   # (m, n, T)

    # Heat: in, R20 (1 + alpha (T - 20)) times the squares; out, (T - wall) / Rth; mass, tau / Rth (heat.rk).
    r20 = I['r20_14'] if branch['awg'] == 14 else I['r20_12'] if branch['awg'] == 12 else I['r20_12'] / 1.59
    alpha = I['alpha']
    rth, tau, wall = drawn['rth'][None, :], drawn['tau'][None, :], drawn['wall'][None, :]
    temp = np.repeat(wall, m, axis=0).astype(np.float64)
    peak = temp.copy()
    over60 = np.zeros((m, n))
    for t in range(MINUTES):
        q = sq[:, :, t] * r20 * rth
        b = np.minimum(q * alpha, 0.95)
        steady = (q * (1 - 20 * alpha) + wall) / (1 - b)
        temp = steady + (temp - steady) * np.exp(-(1 - b) / tau)
        peak = np.maximum(peak, temp)
        over60 += temp > I['termination']

    # The voltage at the kit's outlet, or at the last outlet: the service, less the drop of each segment on the way.
    spot = drawn.get('kit')
    at = spot['at'] if spot is not None else m
    leg = spot['leg'] - 1 if spot is not None else 0
    r = r20 * drawn['lengths']                                          # (n, m)
    drop = np.zeros((n, MINUTES))
    for s in range(at):
        if legs == 1:
            drop += 2 * r[:, s][:, None] * seg[0, s].real
        else:
            other = 1 - leg
            drop += r[:, s][:, None] * (seg[leg, s].real + (seg[leg, s] - seg[other, s]).real)
    outlet = v + drawn.get('roof_rise', 0.0) - drop
    awake = live & (np.abs(outlet) > 1)
    out = {
        'tripped': tripped_at < MINUTES, 'tripped_at': tripped_at,
        'conductors': conductors, 'raw': raw, 'ampacity': AMPACITY[branch['awg']],
        'peak_temp': peak.max(axis=0), 'over60': over60.max(axis=0),
        'peak_amps': np.max([c.max(axis=1) for conds in conductors for c in conds], axis=0),
        'over_rating': np.max([(c > AMPACITY[branch['awg']] + 0.05).sum(axis=1) for conds in conductors for c in conds], axis=0),
        'outlet_max': np.where(awake, outlet, -np.inf).max(axis=1), 'outlet_min': np.where(awake, outlet, np.inf).min(axis=1),
        'load_kwh': sum((l['W'] * live).sum(axis=1) for l in drawn['loads']) / 60000.0 if drawn['loads'] else np.zeros(n),
        'kit_kwh': (kit['W'] * live).sum(axis=1) / 60000.0 if kit is not None else np.zeros(n),
    }
    if kit is not None:
        top = I['trip_high'] * 120
        low = I['trip_low'] * 120
        out['kit_trips'] = ((outlet > top) & live & (kit['amps'] > 0)).any(axis=1) | ((outlet < low) & live & (kit['amps'] > 0)).any(axis=1)
    return out


def gates(branch, with_, without, I):
    """Each gate, for each draw: True where the draw breaks it."""
    # A conductor over its rating with the device, and carrying more than it would without the device, before any
    # breaker opened: so a load that opens the breaker only without the device counts under 'hides' and not here.
    amp = with_['ampacity']
    adds = np.zeros(len(with_['peak_temp']), bool)
    for conds_w, conds_o in zip(with_['raw'], without['raw']):
        for cw, co in zip(conds_w, conds_o):
            adds |= ((cw > amp + 0.05) & (cw > co + 0.05)).any(axis=1)
    # Each gate counts what the device changes. A house whose own loads overheat a wire, or whose service is out of
    # range without the device, is the house's fault: it is reported, and never charged to the device.
    hot = I['insulation']
    top, bottom = I['extreme_top'], I['extreme_bottom']
    return {
        'heat': (with_['peak_temp'] > hot) & (without['peak_temp'] <= hot),
        'adds': adds,
        'hides': without['tripped'] & ~with_['tripped'],
        'voltage': ((with_['outlet_max'] > top) & (without['outlet_max'] <= top))
                   | ((with_['outlet_min'] < bottom) & (without['outlet_min'] >= bottom)),
    }


def house_own(without, I):
    """What the house does without the device: the share of days with a wire over 90 degC or the outlet out of range."""
    return {'heat': float((without['peak_temp'] > I['insulation']).mean()),
            'voltage': float(((without['outlet_max'] > I['extreme_top']) | (without['outlet_min'] < I['extreme_bottom'])).mean())}


GATE_WORDS = {name: (g['words'], g['source'], g['mark']) for name, g in HOUSE['gates'].items()}
SHARE = HOUSE['share']['value']   # a gate fails when more than 1 draw in 20 breaks it: the 95th percentile draw breaks it


def judge_case(branch, with_, without, I):
    """Refuse a branch when its gauge is wrong for its breaker, or when the 95th percentile draw breaks a gate."""
    failed, shares = [], {}
    if branch['breaker'] > AMPACITY[branch['awg']]:
        failed.append('gauge')
    for name, broken in gates(branch, with_, without, I).items():
        shares[name] = float(broken.mean())
        if shares[name] > SHARE:
            failed.append(name)
    return failed, shares


# ---- the cross-check against PLUGS's heat model ---------------------------------------------------------------------

def steady_temp(amps, rth, wall, r20, alpha):
    q = 2 * amps ** 2 * r20 * rth
    return (q * (1 - 20 * alpha) + wall) / (1 - q * alpha)


def heat_model_check(I, rng, n):
    """The same heat balance as plugs-models heat.rk. Points from its port-check, and its loaded-to-the-breaker layer
    (heat_full.rk) beside its first reads (2,000 runs, seed 7, heat.rk's own ranges, 19 November 2026)."""
    hm = HOUSE['heat_model']
    points = [(pt['what'], steady_temp(pt['amps'], pt['rth'], pt['wall'], I['r20_14'], I['alpha']), pt['theirs'])
              for pt in hm['points']]
    rows = []
    hours = hm['from_hour'] + np.arange(hm['minutes']) / 60.0
    sun = place.interp(hours, SUN_H, SUN_V)
    for rec in hm['recorded']:
        cap, (p10, p50, p90) = rec['cap'], rec['p10_p50_p90']
        volts = place.split(rng, *hm['volts'], n)
        dc = place.split(rng, *hm['dc'], n, low=hm['dc_low'])
        haze = I.draw('haze', rng, n)
        rth, tau, wall = I.draw('cable_rth', rng, n), I.draw('cable_tau', rng, n), I.draw('wall_air', rng, n)
        kit_w = np.minimum(cap * dc[:, None] * sun[None, :] * haze[:, None], cap)
        amps = hm['base_amps'] + kit_w / volts[:, None]
        temp = wall.copy()
        peak = wall.copy()
        for t in range(len(hours)):
            q = 2 * amps[:, t] ** 2 * I['r20_14'] * rth
            b = q * I['alpha']
            steady = (q * (1 - 20 * I['alpha']) + wall) / (1 - b)
            temp = steady + (temp - steady) * np.exp(-(1 - b) / tau)
            peak = np.maximum(peak, temp)
        rows.append((cap, (p10, p50, p90), tuple(place.p(peak, q) for q in (10, 50, 90))))
    return points, rows


# ---- the stage -------------------------------------------------------------------------------------------------------

def run(ctx):
    I = inputs(ctx)
    n = place.draws(ctx, full=800, quick=150)
    n_case = place.draws(ctx, full=300, quick=80)
    log_in = ctx.log(STAGE, 'inputs')
    I.log(log_in)
    house = ctx.log(STAGE, 'house')
    preds = []

    # The house with the device on its outdoor receptacle, and the same draws without it.
    rng = place.stream(ctx, 'house')
    results = {}
    for branch in bungalow():
        drawn = draw_branch(branch, I, rng, n, kit=branch['kit'])
        with_ = solve(branch, drawn, I, device=True)
        without = solve(branch, drawn, I, device=False)
        results[branch['name']] = (branch, with_, without)
        name = branch['name']
        src = 'the twin: a branch solver with the heat balance of plugs-models heat.rk'
        place.predict(house, preds, f'{name}: the most current in any conductor', with_['peak_amps'], 'A', 'E', src, case=name)
        place.predict(house, preds, f'{name}: the hottest conductor', with_['peak_temp'], 'degC', 'E', src, case=name)
        place.predict(house, preds, f'{name}: minutes with a conductor over its rating', with_['over_rating'], 'min', 'E', src, case=name)
        place.predict(house, preds, f'{name}: minutes with a conductor over 60 degC', with_['over60'], 'min', 'E', src, case=name)
        place.predict(house, preds, f'{name}: the energy of its loads in the day', with_['load_kwh'], 'kWh', 'E', src, case=name)
        place.predict(house, preds, f'{name}: the highest voltage at its {"device" if branch["kit"] else "last"} outlet',
                      with_['outlet_max'], 'V', 'E', src, case=name)
        house.write('predict', f'{name}: the breaker opens in the day', case=name, unit='chance', mark='E', source=src,
                    probability=float(with_['tripped'].mean()), without_device=float(without['tripped'].mean()))
        preds.append({'what': f'{name}: the breaker opens in the day', 'case': name, 'unit': 'chance',
                      'probability': float(with_['tripped'].mean())})
        if branch['kit']:
            place.predict(house, preds, 'the device: its energy in the day', with_['kit_kwh'], 'kWh', 'E', src, case=name)
            house.write('predict', 'the device trips on its own settings in the day', case=name, unit='chance', mark='E',
                        source=src, probability=float(with_['kit_trips'].mean()))
            preds.append({'what': 'the device trips on its own settings in the day', 'case': name, 'unit': 'chance',
                          'probability': float(with_['kit_trips'].mean())})

    # The same branch with a kit not built to the Specification, and with a rooftop system on the service.
    branch = bungalow()[0]
    drawn = draw_branch(branch, I, place.stream(ctx, 'house-800'), n, kit={'at': 1, 'power': I['kit_800'], 'panel': I['panel_800']})
    big = solve(branch, drawn, I, device=True)
    big_without = solve(branch, drawn, I, device=False)
    place.predict(house, preds, 'outdoor and dining, with an 800 W kit: the hottest conductor', big['peak_temp'], 'degC', 'E',
                  'the twin, with a kit not built to the Specification', case='800 W kit')
    place.predict(house, preds, 'outdoor and dining, with an 800 W kit: minutes with a conductor over its rating',
                  big['over_rating'], 'min', 'E', 'the twin, with a kit not built to the Specification', case='800 W kit')
    drawn = draw_branch(branch, I, place.stream(ctx, 'house-roof'), n, kit=branch['kit'], rooftop=True)
    roof = solve(branch, drawn, I, device=True)
    place.predict(house, preds, 'outdoor and dining, with a rooftop system on the service: the highest voltage at the device',
                  roof['outlet_max'], 'V', 'E', 'the twin, with a hardwired system not built to the Specification', case='rooftop')

    # The device's own verdict: every gate in its allowed placement, then the misuse placement for the hazard list.
    digest = common.register(ctx, STAGE, preds)
    judged = ctx.log(STAGE, 'gates')
    allowed = results['outdoor and dining']
    failed, shares = judge_case(allowed[0], allowed[1], allowed[2], I)
    for name, (words, source, mark) in GATE_WORDS.items():
        if name == 'gauge':
            bad = [b['name'] for b, _, _ in results.values() if b['breaker'] > AMPACITY[b['awg']]]
            judged.write('verdict', words, case='the house', passed=not bad, why=', '.join(bad) or 'every branch',
                         check='design check', limit_source=source, limit_mark=mark)
            continue
        place.judge(judged, words, shares[name], SHARE, 'share of days', 'lower', source, mark, check='the check',
                    case='the device on the outdoor receptacle')
    judged.write('note', 'the house without the device', case='the house', shares=house_own(allowed[2], I),
                 text='the share of days on which the outdoor and dining branch, with no device, has a wire over 90 degC or an outlet out of range: the house\'s own, reported and not charged to the device')
    big_failed, big_shares = judge_case(branch, big, big_without, I)
    judged.write('verdict', 'an 800 W kit not built to the Specification in the same place', case='800 W kit',
                 passed=not big_failed, why=', '.join(big_failed) or 'no gate broken', shares=big_shares, check='the check')
    kitchen = bungalow()[1]
    drawn = draw_branch(kitchen, I, place.stream(ctx, 'house-misuse'), n, kit={'at': 2, 'leg': 1})
    misuse_w = solve(kitchen, drawn, I, device=True)
    misuse_o = solve(kitchen, drawn, I, device=False)
    misuse_failed, misuse_shares = judge_case(kitchen, misuse_w, misuse_o, I)
    hazards = [{'placement': 'on one leg of the split kitchen receptacle (misuse)', 'gates': misuse_failed,
                'shares': misuse_shares}] if misuse_failed else []
    judged.write('verdict', 'misuse: the device on one leg of the split kitchen receptacle', case='misuse',
                 passed=not misuse_failed, why=', '.join(misuse_failed) or 'no gate broken', shares=misuse_shares,
                 check='the check', note='a failure only under misuse goes on the hazard list and does not fail the stage')

    drawn = draw_branch(kitchen, I, place.stream(ctx, 'house-misuse-800'), n, kit={'at': 2, 'leg': 1, 'power': I['kit_800'], 'panel': I['panel_800']})
    misuse8_w = solve(kitchen, drawn, I, device=True)
    misuse8_o = solve(kitchen, drawn, I, device=False)
    misuse8_failed, misuse8_shares = judge_case(kitchen, misuse8_w, misuse8_o, I)
    judged.write('verdict', 'misuse: an 800 W kit on one leg of the split kitchen receptacle', case='misuse, 800 W kit',
                 passed=not misuse8_failed, why=', '.join(misuse8_failed) or 'no gate broken', shares=misuse8_shares,
                 check='the check', neutral_amps=place.triple(misuse8_w['raw'][0][2].max(axis=1)))
    if misuse8_failed:
        hazards.append({'placement': 'an 800 W kit, not built to the Specification, on one leg of the split kitchen receptacle',
                        'gates': misuse8_failed, 'shares': misuse8_shares})
    neutral_250 = place.triple(misuse_w['raw'][0][2].max(axis=1))
    judged.write('note', 'the shared neutral with this device on the split receptacle',
                 text=f"the most current on the kitchen's shared neutral in the day: {neutral_250['p5']:.1f} / "
                      f"{neutral_250['p50']:.1f} / {neutral_250['p95']:.1f} A, against its rating of 15 A")

    # The cross-check against the heat model, and the stage 5 paper's arithmetic.
    models = ctx.log(STAGE, 'models')
    paper = abs(-I['kit_800'] / 120 - I['kettle'] / 120)
    hm = HOUSE['heat_model']
    agree_paper = abs(paper - hm['paper_amps']) <= 0.05
    models.write('compare', "the stage 5 paper's split receptacle: an 800 W kit on one leg, a 1,500 W kettle on the other",
                 ours=round(paper, 2), theirs=hm['paper_amps'], unit='A', tolerance=0.05, agree=agree_paper,
                 other=hm['paper_source'])
    mine = abs(-I['device_current'] - I['kettle'] / 120)
    models.write('note', 'the same split receptacle with this device',
                 text=f'its declared 3 A and a 1,500 W kettle put {mine:.1f} A on the 15 A neutral, for as long as the '
                      f'kettle boils; at the clear-day peak of 1 March it sends about 1.6 A, which makes {1.6 + 12.5:.1f} A')
    points, rows = heat_model_check(I, place.stream(ctx, 'heat-model'), place.draws(ctx, full=2000, quick=400))
    agree = [agree_paper]
    for what, ours, theirs in points:
        ok = abs(ours - theirs) <= 0.05
        agree.append(ok)
        models.write('compare', f'steady temperature, {what}', ours=round(ours, 2), theirs=theirs, unit='degC',
                     tolerance=0.05, agree=ok, other=hm['points_source'])
    for cap, theirs, ours in rows:
        gap = ours[1] - theirs[1]
        ok = abs(gap) <= 3.0
        agree.append(ok)
        models.write('compare', f'loaded to the breaker with a {cap} W kit: the peak temperature, P10 / P50 / P90',
                     ours=[round(x, 1) for x in ours], theirs=list(theirs), unit='degC', tolerance='3 K at P50',
                     agree=ok, other=hm['recorded_source'])

    # The pool.
    pool, path = place.load_pool(STAGE)
    window = (pool['kit']['from'], pool['kit']['to'])
    sorting = []
    for i, case in enumerate(pool['cases']):
        branch = dict(case['branch'], name=case['case'])
        drawn = draw_branch(branch, I, place.stream(ctx, f'pool-{i}'), n_case, kit=branch.get('kit'),
                            service=case.get('service'), sun=False, window=window)
        with_ = solve(branch, drawn, I, device=True)
        without = solve(branch, drawn, I, device=False)
        case_failed, case_shares = judge_case(branch, with_, without, I)
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(case_failed),
                        'why': ('breaks the gate: ' + '; '.join(GATE_WORDS[g][0] for g in case_failed) if case_failed else 'every gate holds'),
                        'check': 'the check, and a design check of the gauge', 'shares': case_shares})
    pool_log = ctx.log(STAGE, 'pool')
    sorted_ = place.sort_pool(pool_log, sorting, f'{path.name}: house branches, each refused when a gate breaks')

    marks = I.marks()
    verdict = 'pass' if not failed else 'fail'
    summary = {
        'device': {'placement': 'the outdoor receptacle, which shares its branch with the dining room',
                   'gates_failed': failed, 'shares': shares},
        'hazards': hazards, 'pool': sorted_, 'inputs': marks, 'inputs_line': I.line(),
        'models_agree': f'{sum(agree)} of {len(agree)} comparisons with plugs-models heat',
        'predictions_sha256': digest, 'why_not_yet': WHY_NOT_YET, 'check': 'the check: predict now, measure at Rev 1; the gauge gate is a design check',
        'counterpart': 'a test house, then volunteer homes (Rev 1)', 'place_file': place.file_line('house'),
    }
    return common.summary(ctx, STAGE, verdict, sorted_['score'],
                          ['inputs', 'house', 'gates', 'models', 'pool'], **summary)
