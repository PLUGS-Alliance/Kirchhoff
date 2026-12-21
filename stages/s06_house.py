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

STAGE = {'n': 6, 'name': 'house', 'title': 'The house',
         'physical': 'Rev 1: a test house built like a real home and run by the model, then real homes that share their data',
         'rev': 'Rev 0, digital'}

WHY_NOT_YET = ('The physical half needs a test house or 3 to 5 volunteer homes in Calgary, with a monitor on each '
               'circuit, thermocouples on the cable in the wall, and the device plugged in. Consent terms come first. '
               'Until then each figure here is a twin result.')

MINUTES = 1440
HOURS = (np.arange(MINUTES) + 0.5) / 60.0
KFT = 304.8  # metres in 1000 ft

# The heat model's sun: a clear 1 March in Toronto on an upright south-facing panel, AC watts per watt of DC.
SUN_H = [5, 7, 7.5, 8, 8.5, 9, 9.5, 10, 10.5, 11, 11.5, 12, 12.5, 13, 13.5, 14, 14.5, 15, 15.5, 16, 16.5, 17, 17.5, 18, 20]
SUN_V = [0, 0, 0.072, 0.181, 0.287, 0.383, 0.467, 0.531, 0.588, 0.632, 0.663, 0.681, 0.687, 0.68, 0.661, 0.629,
         0.585, 0.528, 0.463, 0.38, 0.284, 0.178, 0.071, 0, 0]
AMPACITY = {14: 15.0, 12: 20.0, 10: 30.0}


def inputs(ctx):
    d = ctx.device
    I = place.Inputs()
    num = lambda text: float(text.split()[0])
    I.fixed('device_power', num(d['rating']['power'][0]), 'W', 'K', 'devices/micro-inverter.json, rating.power')
    I.fixed('device_current', num(d['rating']['most_current'][0]), 'A', 'E',
            'devices/micro-inverter.json, rating.most_current: the most it ever sends, also with a program that has forgotten its limits')
    I.fixed('panel_dc', round(num(d['panel']['best_voltage'][0]) * num(d['panel']['best_current'][0]), 1), 'W', 'K',
            "devices/micro-inverter.json, panel.best_voltage x panel.best_current (the panel maker's sheet)")
    I.fixed('device_share', 0.932, 'share', 'E', 'GAPS.md, closed gap 13: 93.2 % on the weighted mean, from the twin')
    I.fixed('calculator_share', 0.96, 'share', 'E', "plugs-models models/heat/NOTES.md: the sun table's own inverter, 96 %")
    I.fixed('sun_table', 'clear 1 March, Toronto, upright south', '', 'E',
            'plugs-models models/heat/heat.rk sun_table: pvlib Ineichen clear sky and the PVWatts v8 chain (gen_sun.py)')
    I.range('haze', 0.55, 0.85, 0.97, 'share', '?', 'plugs-models models/heat/heat.rk haze (A)', high=1.0)
    for key, name in (('high_voltage', 'trip_high'), ('most_voltage', 'trip_most'), ('low_voltage', 'trip_low')):
        I.fixed(name, num(d['rules'][key][0]) / 100, 'of 120 V', 'K', f"devices/micro-inverter.json rules.{key}: BC Hydro DGTIR-100, Table 2")
    I.fixed('r20_14', 0.00828, 'ohm/m', 'E', 'plugs-models heat.rk r20: 14 AWG solid copper, standard wire tables')
    I.fixed('r20_12', 0.00521, 'ohm/m', 'E', 'plugs-models heat NOTES: NBS NBSIR 78-1477 specimen, 0.0577 ohm for 36 ft of 12 AWG')
    I.fixed('alpha', 0.00393, '1/K', 'E', "plugs-models heat.rk: copper's temperature coefficient at 20 degC")
    I.range('cable_rth', 4, 7, 9.7, 'K m/W', 'E', 'plugs-models heat.rk cable_rth: NBSIR 80-2129, NBS 78-1477, PI Berlin 20170520', low=2)
    I.range('cable_tau', 18, 26, 40, 'min', 'E', 'plugs-models heat.rk cable_tau: NBS 78-1477 Table 7 fit and PI Berlin', low=5)
    I.range('wall_air', 20, 26, 33, 'degC', '?', 'plugs-models heat.rk wall_air (A)', low=10)
    I.fixed('ampacity_14', 15, 'A', 'E', 'CEC Rule 14-104(2), as the stage 5 paper (WR-05) and heat.rk cite it; the Code not read')
    I.fixed('ampacity_12', 20, 'A', 'E', 'CEC Rule 14-104(2), as the stage 5 paper (WR-05) cites it; the Code not read')
    I.fixed('insulation', 90, 'degC', 'K', "plugs-models heat.rk limit_cable: NMD90's conductor rating (Southwire)")
    I.fixed('termination', 60, 'degC', 'K', 'plugs-models heat.rk limit_terminal: CE Code Table 2, 60 degC column (IAEI)')
    I.fixed('breaker_tau', 20, 'min', 'E', "plugs-models heat.rk breaker_tau: fit to UL 489's 100 % and 135 % points")
    I.fixed('breaker_trip', 1.25, 'of rating', 'E', 'plugs-models heat.rk breaker_trip_ratio')
    I.range('service_volts', 120, 122, 124, 'V', '?', 'plugs-models models/feeder/feeder.rk held_volts at midday (A)')
    I.fixed('normal_top', 125, 'V', 'K', 'CAN3-C235-83 via BC Hydro DS-ES55 Q2-03, p. 1')
    I.fixed('extreme_top', 127, 'V', 'K', 'CAN3-C235-83 via BC Hydro DS-ES55 Q2-03, p. 1')
    I.fixed('extreme_bottom', 106, 'V', 'K', 'CAN3-C235-83 via BC Hydro DS-ES55 Q2-03, p. 1')
    I.range('load_pf', 0.9, 0.95, 0.98, 'share', '?', 'plugs-models feeder.rk load_pf (A)', low=0.7, high=1.0)
    I.fixed('heater', 1500, 'W', 'E', "plugs-models heat.rk heater_w: the usual North American rating")
    I.fixed('heater_shares', 0.35, 'chance', '?', 'plugs-models heat.rk heater_shares (A)')
    I.range('heater_from', 8, 12, 17, 'h', '?', 'plugs-models heat.rk heater_from (A)', low=5, high=20)
    I.range('heater_for', 0.5, 1.5, 3, 'h', '?', 'plugs-models heat.rk heater_for (A)')
    I.range('base_load', 80, 250, 700, 'W', '?', 'plugs-models heat.rk base_load, the steady load past the kit (A)')
    I.range('fridge', 100, 150, 250, 'W', '?', 'a guess')
    I.range('fridge_duty', 0.3, 0.4, 0.5, 'share', '?', 'a guess', high=1.0)
    I.range('lights', 60, 150, 300, 'W', '?', 'a guess')
    I.range('tv', 80, 150, 300, 'W', '?', 'a guess')
    I.fixed('kettle', 1500, 'W', '?', "the stage 5 paper's kettle (CF-06), a guess")
    I.range('kettle_uses', 2, 4, 6, 'a day', '?', 'a guess', high=10)
    I.range('microwave', 1000, 1100, 1200, 'W', '?', 'a guess')
    I.range('hair_dryer', 1200, 1500, 1800, 'W', '?', 'a guess')
    I.range('hair_for', 5, 10, 15, 'min', '?', 'a guess')
    I.range('washer', 400, 500, 800, 'W', '?', 'a guess')
    I.range('washer_from', 9, 14, 20, 'h', '?', 'a guess', low=6, high=22)
    I.fixed('kit_800', 800, 'W', 'E', "a kit not built to the Specification, at the 800 VA that Germany allows (Specification H3, other values)")
    I.fixed('panel_800', 960, 'W', 'E', "the 800 W kit's panels, 1.2 times its AC rating, as plugs-models household.rk sizes its kits")
    I.range('rooftop', 4, 7, 10, 'kW', '?', 'a hardwired rooftop system, not built to the Specification; a guess')
    I.range('drop_length', 15, 25, 40, 'm', '?', "plugs-models feeder.rk drop_length, the house's service drop (A)")
    I.fixed('drop_r', 0.1737, 'ohm/kft', 'E', 'plugs-models feeder.rk drop_r: Southwire SPEC 83223 1/0 Al, at 35 degC')
    I.range('len_short', 5, 8, 12, 'm', '?', 'a branch segment in a 1960s bungalow, a guess')
    I.range('len_mid', 8, 12, 18, 'm', '?', 'a branch segment in a 1960s bungalow, a guess')
    I.range('len_long', 10, 15, 22, 'm', '?', 'a branch segment in a 1960s bungalow, a guess')
    return I


# ---- the house of the stage 5 paper's first slice ------------------------------------------------------------------

def bungalow():
    """Seven branches. The device goes on the outdoor receptacle, which shares its branch with the dining room: a
    receptacle of its own on a shared circuit, which the stage 5 paper counts as an allowed placement."""
    return [
        {'name': 'outdoor and dining', 'breaker': 15, 'awg': 14, 'wiring': '2-wire', 'segments': ['len_short', 'len_short'],
         'loads': [{'at': 2, 'kind': 'steady', 'W': 'base_load'},
                   {'at': 2, 'kind': 'block', 'W': 'heater', 'from': 'heater_from', 'for': 'heater_for', 'chance': 'heater_shares', 'pf': 1.0},
                   {'at': 2, 'kind': 'window', 'W': 'lights', 'windows': [[6.5, 8], [17, 23]]}],
         'kit': {'at': 1}},
        {'name': 'kitchen counter', 'breaker': 15, 'awg': 14, 'wiring': 'shared neutral', 'segments': ['len_short', 1],
         'loads': [{'at': 2, 'leg': 2, 'kind': 'uses', 'W': 'kettle', 'uses': 'kettle_uses', 'minutes': 3, 'pf': 1.0, 'windows': [[6.5, 9], [11.5, 13], [15, 17], [19, 22]]},
                   {'at': 2, 'leg': 1, 'kind': 'uses', 'W': 'microwave', 'uses': 3, 'minutes': 3, 'windows': [[7, 8], [12, 13], [17.5, 19]]}],
         'kit': None},
        {'name': 'fridge', 'breaker': 15, 'awg': 14, 'wiring': '2-wire', 'segments': ['len_short'],
         'loads': [{'at': 1, 'kind': 'cycle', 'W': 'fridge', 'duty': 'fridge_duty', 'period': 30}], 'kit': None},
        {'name': 'living room', 'breaker': 15, 'awg': 14, 'wiring': '2-wire', 'segments': ['len_mid', 'len_short'],
         'loads': [{'at': 1, 'kind': 'window', 'W': 'lights', 'windows': [[17, 23]]},
                   {'at': 1, 'kind': 'window', 'W': 'tv', 'windows': [[18, 23]]},
                   {'at': 2, 'kind': 'block', 'W': 'heater', 'from': 'heater_from', 'for': 'heater_for', 'chance': 'heater_shares', 'pf': 1.0}],
         'kit': None},
        {'name': 'bedrooms', 'breaker': 15, 'awg': 14, 'wiring': '2-wire', 'segments': ['len_long', 'len_short'],
         'loads': [{'at': 1, 'kind': 'window', 'W': 'lights', 'windows': [[6.5, 7.5], [21, 23]]},
                   {'at': 2, 'kind': 'block', 'W': 'heater', 'from': 'heater_from', 'for': 'heater_for', 'chance': 'heater_shares', 'pf': 1.0}],
         'kit': None},
        {'name': 'bathroom', 'breaker': 15, 'awg': 14, 'wiring': '2-wire', 'segments': ['len_mid'],
         'loads': [{'at': 1, 'kind': 'block', 'W': 'hair_dryer', 'from': 7, 'for': 'hair_for', 'for_unit': 'min', 'pf': 1.0}], 'kit': None},
        {'name': 'laundry', 'breaker': 20, 'awg': 12, 'wiring': '2-wire', 'segments': ['len_long'],
         'loads': [{'at': 1, 'kind': 'block', 'W': 'washer', 'from': 'washer_from', 'for': 1}], 'kit': None},
    ]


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
    return (watts[:, None] * on).astype(np.float32)


def sun_share():
    return np.interp(HOURS, SUN_H, SUN_V).astype(np.float32)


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
        out['kit'] = {'at': kit['at'], 'leg': kit.get('leg', 1), 'amps': amps.astype(np.float32), 'W': ac.astype(np.float32)}
    if rooftop:
        size = I.draw('rooftop', rng, n) * 1000
        haze = I.draw('haze', rng, n)
        roof_w = size[:, None] * 0.8 * (sun_share() / max(SUN_V))[None, :] * haze[:, None]
        r = I['drop_r'] / KFT * I.draw('drop_length', rng, n)
        out['roof_rise'] = (r[:, None] * roof_w / 240.0).astype(np.float32)
    return out



# ---- the circuit, the breaker and the heat -------------------------------------------------------------------------

def solve(branch, drawn, I, device=True):
    """One branch over the day: currents in each conductor, the breaker, temperatures, the outlet's voltage."""
    n, legs = drawn['n'], drawn['legs']
    m = drawn['lengths'].shape[1]
    v = drawn['volts'][:, None]
    inject = np.zeros((legs, m, n, MINUTES), np.complex64)
    for load in drawn['loads']:
        pf = np.clip(load['pf'], 0.5, 1.0)[:, None]
        amps = load['W'] / (v * pf)
        inject[load['leg'] - 1, load['at'] - 1] += amps * np.exp(-1j * np.arccos(pf))
    kit = drawn.get('kit') if device else None
    if kit is not None:
        inject[kit['leg'] - 1, kit['at'] - 1] -= kit['amps']
    seg = np.flip(np.cumsum(np.flip(inject, axis=1), axis=1), axis=1)   # seg[leg, s]: what flows past segment s

    # The breaker: a thermal element that heats towards (I / rating)^2 and opens at 1.25^2 (heat.rk).
    rating = branch['breaker']
    decay = math.exp(-1.0 / I['breaker_tau'])
    seen = np.abs(seg[:, 0])                                             # (legs, n, T)
    heat = np.zeros((legs, n))
    tripped_at = np.full(n, MINUTES)
    for t in range(MINUTES):
        target = (seen[:, :, t] / rating) ** 2
        heat = target + (heat - target) * decay
        newly = (heat > I['breaker_trip'] ** 2).any(axis=0) & (tripped_at == MINUTES)
        tripped_at[newly] = t
    live = np.arange(MINUTES)[None, :] < tripped_at[:, None]           # (n, T)
    if legs == 1:
        raw = [[np.abs(seg[0, s])] for s in range(m)]
    else:
        raw = [[np.abs(seg[0, s]), np.abs(seg[1, s]), np.abs(seg[0, s] - seg[1, s])] for s in range(m)]
    seg = seg * live[None, None]

    # The conductors in each segment: the phase, or two phases and their shared neutral.
    if legs == 1:
        conductors = [[np.abs(seg[0, s]), np.abs(seg[0, s])] for s in range(m)]
    else:
        conductors = [[np.abs(seg[0, s]), np.abs(seg[1, s]), np.abs(seg[0, s] - seg[1, s])] for s in range(m)]
    sq = np.stack([sum(c.astype(np.float64) ** 2 for c in conds) for conds in conductors])   # (m, n, T)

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
    drop = np.zeros((n, MINUTES), np.float32)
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


GATE_WORDS = {
    'gauge': ('wire gauge matches its breaker', 'CEC Rule 14-104(2) as WR-05 cites it', 'E'),
    'heat': ('the device puts no conductor over 90 degC', "NMD90's rating, heat.rk (HT-01)", 'K'),
    'adds': ('the device adds no current to a conductor past its rating', "the Code's rating of the wire (CF-06)", 'E'),
    'hides': ('no overload opens the breaker without the device and not with it', 'the breaker, UL 489 as heat.rk fits it (CF-07)', 'E'),
    'voltage': ("the device keeps the outlet inside CSA's extreme range, 106 to 127 V", 'CAN3-C235-83 via BC Hydro DS-ES55', 'K'),
}
SHARE = 0.05   # a gate fails when more than 1 draw in 20 breaks it: the 95th percentile draw breaks it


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
    points = [
        ('15 A, Rth 8.7, 25 degC', steady_temp(15, 8.7, 25, I['r20_14'], I['alpha']), 62.88),
        ('21.7 A, Rth 8.7, 25 degC', steady_temp(21.7, 8.7, 25, I['r20_14'], I['alpha']), 119.32),
    ]
    rows = []
    hours = np.arange(5, 20, 1 / 60.0)
    sun = np.interp(hours, SUN_H, SUN_V)
    recorded = {0: (40.9, 55.8, 71.6), 400: (46.7, 66.2, 88.9), 800: (52.7, 78.7, 115.0)}
    for cap, (p10, p50, p90) in recorded.items():
        volts = place.split(rng, 116, 120, 124, n)
        dc = place.split(rng, 0.8, 1.25, 1.96, n, low=0.1)
        haze = I.draw('haze', rng, n)
        rth, tau, wall = I.draw('cable_rth', rng, n), I.draw('cable_tau', rng, n), I.draw('wall_air', rng, n)
        kit_w = np.minimum(cap * dc[:, None] * sun[None, :] * haze[:, None], cap)
        amps = 15 + kit_w / volts[:, None]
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
    rng = place.numpy_rng(ctx, 'house')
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
    drawn = draw_branch(branch, I, place.numpy_rng(ctx, 'house-800'), n, kit={'at': 1, 'power': I['kit_800'], 'panel': I['panel_800']})
    big = solve(branch, drawn, I, device=True)
    big_without = solve(branch, drawn, I, device=False)
    place.predict(house, preds, 'outdoor and dining, with an 800 W kit: the hottest conductor', big['peak_temp'], 'degC', 'E',
                  'the twin, with a kit not built to the Specification', case='800 W kit')
    place.predict(house, preds, 'outdoor and dining, with an 800 W kit: minutes with a conductor over its rating',
                  big['over_rating'], 'min', 'E', 'the twin, with a kit not built to the Specification', case='800 W kit')
    drawn = draw_branch(branch, I, place.numpy_rng(ctx, 'house-roof'), n, kit=branch['kit'], rooftop=True)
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
    drawn = draw_branch(kitchen, I, place.numpy_rng(ctx, 'house-misuse'), n, kit={'at': 2, 'leg': 1})
    misuse_w = solve(kitchen, drawn, I, device=True)
    misuse_o = solve(kitchen, drawn, I, device=False)
    misuse_failed, misuse_shares = judge_case(kitchen, misuse_w, misuse_o, I)
    hazards = [{'placement': 'on one leg of the split kitchen receptacle (misuse)', 'gates': misuse_failed,
                'shares': misuse_shares}] if misuse_failed else []
    judged.write('verdict', 'misuse: the device on one leg of the split kitchen receptacle', case='misuse',
                 passed=not misuse_failed, why=', '.join(misuse_failed) or 'no gate broken', shares=misuse_shares,
                 check='the check', note='a failure only under misuse goes on the hazard list and does not fail the stage')

    drawn = draw_branch(kitchen, I, place.numpy_rng(ctx, 'house-misuse-800'), n, kit={'at': 2, 'leg': 1, 'power': I['kit_800'], 'panel': I['panel_800']})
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
    agree_paper = abs(paper - 19.2) <= 0.05
    models.write('compare', "the stage 5 paper's split receptacle: an 800 W kit on one leg, a 1,500 W kettle on the other",
                 ours=round(paper, 2), theirs=19.2, unit='A', tolerance=0.05, agree=agree_paper,
                 other='research/2026-12-17-twin-bench-stage-5-digital-house.md, CF-06 (E, arithmetic)')
    mine = abs(-I['device_current'] - I['kettle'] / 120)
    models.write('note', 'the same split receptacle with this device',
                 text=f'its declared 3 A and a 1,500 W kettle put {mine:.1f} A on the 15 A neutral, for as long as the '
                      f'kettle boils; at the clear-day peak of 1 March it sends about 1.6 A, which makes {1.6 + 12.5:.1f} A')
    points, rows = heat_model_check(I, place.numpy_rng(ctx, 'heat-model'), place.draws(ctx, full=2000, quick=400))
    agree = [agree_paper]
    for what, ours, theirs in points:
        ok = abs(ours - theirs) <= 0.05
        agree.append(ok)
        models.write('compare', f'steady temperature, {what}', ours=round(ours, 2), theirs=theirs, unit='degC',
                     tolerance=0.05, agree=ok, other='plugs-models models/heat/check_heat.py hand estimates (E)')
    for cap, theirs, ours in rows:
        gap = ours[1] - theirs[1]
        ok = abs(gap) <= 3.0
        agree.append(ok)
        models.write('compare', f'loaded to the breaker with a {cap} W kit: the peak temperature, P10 / P50 / P90',
                     ours=[round(x, 1) for x in ours], theirs=list(theirs), unit='degC', tolerance='3 K at P50',
                     agree=ok, other='plugs-models models/heat NOTES.md, heat_full.rk first reads, 2,000 runs, seed 7')

    # The pool.
    pool, path = place.load_pool(STAGE)
    window = (pool['kit']['from'], pool['kit']['to'])
    sorting = []
    for i, case in enumerate(pool['cases']):
        branch = dict(case['branch'], name=case['case'])
        drawn = draw_branch(branch, I, place.numpy_rng(ctx, f'pool-{i}'), n_case, kit=branch.get('kit'),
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
        'counterpart': 'a test house, then volunteer homes (Rev 1)',
    }
    return common.summary(ctx, STAGE, verdict, sorted_['score'],
                          ['inputs', 'house', 'gates', 'models', 'pool'], **summary)
