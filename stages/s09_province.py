"""Stage 9, the province: the fleet's trip settings against the frequency and voltage events of a provincial grid.

Each unit trips when the frequency or the voltage leaves a band for longer than a time. The bands and times are the
utility's (the Specification's settings_by_utility, from each utility's own text). A fleet of one model carries one
profile, and the maker's tolerance spreads each unit's threshold a little around it. Essay 4's two proofs say what
that means for a crowd: units with one threshold trip all together or not at all; units whose thresholds are spread
over a band trip no more than the share of the band the event has crossed.

This stage draws synthetic events (marked ?): a dip to 59.3 Hz, a deeper dip to 58.9 Hz, a fast rise to 61.3 Hz and a
voltage sag with a slow recovery. For each profile it predicts the share of the fleet that trips at once. It judges the
device's own profile, BC Hydro's fixed one, in British Columbia, and says what the same profile would do in the other
three provinces whose rules the Specification holds. The province's rule for what a unit must ride through is the
limit (Specification H7): Hydro-Québec's own list in Québec, and IEEE 1547 Category II elsewhere.

What runs is a design check of each profile against the rules, and the check of the stages paper for the crowd.
"""
import math

import numpy as np

import common, place

STAGE = {'n': 9, 'name': 'province', 'title': 'The province',
         'physical': "Rev 3: a system operator's frequency and voltage records of real events, beside a count of units by profile",
         'rev': 'Rev 0, digital'}

WHY_NOT_YET = ("The physical half needs a system operator's (AESO, BC Hydro, Hydro-Québec, IESO) recorded frequency and "
               'voltage through real events, and a count of units by profile. A test station can trip one unit on a '
               'grid simulator at each setting (H5, H6); only the grid shows a fleet. Rev 3.')

INF = math.inf
SHARE = 0.05

# The Specification's settings_by_utility: for each kind, the stages (threshold, longest time on). V in % of nominal.
PROFILES = {
    'BC Hydro, fixed': {'f_low': [(59.0, 0.16)], 'f_high': [(61.0, 0.16)],
                        'v_low': [(88, 2.0), (50, 0.16)], 'v_high': [(110, 2.0), (120, 0.16)]},
    'BC Hydro, adjustable': {'f_low': [(59.0, 300), (57.0, 0.16)], 'f_high': [(61.0, 0.16)],
                             'v_low': [(88, 2.0), (50, 0.16)], 'v_high': [(110, 2.0), (120, 0.16)]},
    'Hydro-Québec': {'f_low': [(58.5, 180), (55.5, 0.35)], 'f_high': [(61.5, 180), (61.7, 0.35)],
                     'v_low': [(88, 21), (50, 2.0)], 'v_high': [(110, 13), (120, 0.16), (137, 0.017)]},
    'FortisAlberta': {'f_low': [(58.5, 300), (56.5, 0.16)], 'f_high': [(61.2, 300), (62.0, 0.16)],
                      'v_low': [(88, 10), (45, 0.16)], 'v_high': [(110, 2.0), (120, 0.16)]},
    'Hydro One': {'f_low': [(58.8, 299), (57.0, 0.16)], 'f_high': [(61.2, 299), (62.0, 0.16)],
                  'v_low': [(88, 5), (45, 0.16)], 'v_high': [(110, 1.0), (120, 0.16)]},
    'IEEE Cat II': {'f_low': [(58.5, 300), (56.5, 0.16)], 'f_high': [(61.2, 300), (62.0, 0.16)],
                    'v_low': [(70, 10), (45, 0.16)], 'v_high': [(110, 2.0), (120, 0.16)]},
    'IEEE Cat III': {'f_low': [(58.5, 300), (56.5, 0.16)], 'f_high': [(61.2, 300), (62.0, 0.16)],
                     'v_low': [(88, 21), (50, 2.0)], 'v_high': [(110, 13), (120, 0.16)]},
    # Profiles of the pool's planted fleets, not of any utility.
    'set at 59.5 Hz': {'f_low': [(59.5, 0.16)], 'f_high': [(61.0, 0.16)], 'v_low': [(88, 2.0), (50, 0.16)], 'v_high': [(110, 2.0)]},
    '88 % in 0.16 s': {'f_low': [(58.5, 300)], 'f_high': [(61.5, 180)], 'v_low': [(88, 0.16), (50, 0.16)], 'v_high': [(110, 2.0)]},
    'no frequency trip': {'f_low': [], 'f_high': [], 'v_low': [(88, 10), (45, 0.16)], 'v_high': [(110, 2.0)]},
}
UTILITY = {'British Columbia': 'BC Hydro, fixed', 'Québec': 'Hydro-Québec', 'Alberta': 'FortisAlberta', 'Ontario': 'Hydro One'}

# What a unit must stay on through: (low, high, seconds). Québec's is Hydro-Québec's own list (K). Elsewhere IEEE 1547
# Category II, from memory and not read (?), and in British Columbia the band inside BC Hydro's own fixed settings (K).
RIDE = {
    'Québec': {'frequency': [(58.5, 59.4, 660), (57.5, 58.5, 90), (59.4, 60.6, INF), (60.6, 61.5, 660), (61.5, 61.7, 90)],
               'voltage': [(70, 88, 20), (50, 70, 10), (88, 110, INF)]},
    'Alberta': {'frequency': [(58.8, 61.2, INF), (57.0, 58.8, 299), (61.2, 61.8, 299)], 'voltage': [(88, 110, INF), (65, 88, 3)]},
    'Ontario': {'frequency': [(58.8, 61.2, INF), (57.0, 58.8, 299), (61.2, 61.8, 299)], 'voltage': [(88, 110, INF), (65, 88, 3)]},
    'British Columbia': {'frequency': [(59.0, 61.0, INF)], 'voltage': [(88, 110, INF)]},
}
RIDE_SOURCE = {'Québec': ('Hydro-Québec, the must-stay-on list (Specification settings_by_utility)', 'K'),
               'Alberta': ('IEEE 1547 Category II (Specification H7), the bands from memory, not read', '?'),
               'Ontario': ('IEEE 1547 Category II, the bands from memory, not read; the Specification names no category for Ontario', '?'),
               'British Columbia': ("BC Hydro DGTIR-100's own fixed settings, Tables 2 and 3", 'K')}


def inputs(ctx):
    I = place.Inputs()
    I.fixed('settings', 'settings_by_utility', '', 'K', "requirements/specification.json via the Specification's stamp: each utility's own text, 2026-12-19; the IEEE columns E")
    I.fixed('device_profile', 'BC Hydro, fixed', '', 'K', 'devices/micro-inverter.json rules: dgtir Tables 2 and 3, 59 Hz a fixed set point')
    I.fixed('device_power', 250, 'W', 'K', 'devices/micro-inverter.json, rating.power')
    I.range('sigma_f', 0.003, 0.005, 0.008, 'Hz', '?', "a unit's error on its frequency threshold: the crystal's 50 ppm (E) gives 0.003 Hz; IEEE 1547's 10 mHz accuracy, from memory, read as two sigma")
    I.range('sigma_v', 0.3, 0.5, 1.0, '% of nominal', 'E', "a unit's error on its voltage threshold: devices/micro-inverter.json tolerance.divider 1 %, read as two sigma")
    I.range('dip_nadir', 59.2, 59.3, 59.4, 'Hz', '?', 'a synthetic event: the loss of a large unit')
    I.range('deep_nadir', 58.8, 58.9, 59.0, 'Hz', '?', 'a synthetic event: the loss of a large unit in a small grid, or an intertie')
    I.range('fall', 3, 5, 8, 's', '?', 'a synthetic event: seconds from 60 Hz to the nadir', low=0.5)
    I.range('hold', 2, 5, 10, 's', '?', 'a synthetic event: seconds at the nadir', low=0.0)
    I.range('recover', 30, 60, 120, 's', '?', 'a synthetic event: seconds from the nadir back to 59.8 Hz', low=5)
    I.range('rise_peak', 61.1, 61.3, 61.5, 'Hz', '?', 'a synthetic event: the loss of a large load or an export line')
    I.range('rise_hold', 1, 3, 6, 's', '?', 'a synthetic event: seconds near the peak', low=0.0)
    I.range('rise_back', 10, 20, 40, 's', '?', 'a synthetic event: seconds from the peak back to 60.2 Hz', low=2)
    I.range('sag_depth', 40, 60, 80, '% of nominal', '?', 'a synthetic event: a fault on the transmission system', low=5, high=95)
    I.range('sag_clear', 0.08, 0.15, 0.3, 's', '?', 'a synthetic event: seconds until the fault clears', low=0.03)
    I.range('sag_recover', 2, 5, 12, 's', '?', 'a synthetic event: seconds for motors to bring the voltage back to 92 % (a delayed recovery)', low=0.2)
    I.range('fleet_units', 1000, 20000, 200000, 'units', '?', 'a guess: units of this device in one province')
    I.range('sun', 0.3, 0.7, 0.95, 'share', '?', "a guess: the light when the event comes, as a share of the unit's full output", high=1.0)
    I.fixed('alberta_peak', 12000, 'MW', '?', "Alberta's peak load, about 12 GW from memory; not found in the repository")
    I.fixed('spread_band', '50.2 to 51.5 Hz', '', 'K', 'essay 4, spread_share_le; Germany SysStabV, 20 July 2012')
    return I


# ---- events and trips -------------------------------------------------------------------------------------------------

def time_beyond(kind, theta, ev):
    """Seconds the event stays continuously beyond theta: under it for 'low', over it for 'high'. Arrays broadcast."""
    if kind == 'f_low':
        nadir, fall, hold, rec = ev['nadir'], ev['fall'], ev['hold'], ev['recover']
        t_in = fall * (60 - theta) / (60 - nadir)
        t_out = np.where(theta < 59.8, fall + hold + rec * (theta - nadir) / (59.8 - nadir), INF)
        return np.where(theta > nadir, t_out - t_in, 0.0)
    if kind == 'f_high':
        peak, rise, hold, back = ev['peak'], ev['rise'], ev['hold'], ev['back']
        t_in = rise * (theta - 60) / (peak - 60)
        t_out = np.where(theta > 60.2, rise + hold + back * (peak - theta) / (peak - 60.2), INF)
        return np.where(theta < peak, t_out - t_in, 0.0)
    if kind == 'v_low':
        depth, clear, rec = ev['depth'], ev['clear'], ev['recover']
        t_out = np.where(theta < 92, clear + rec * (theta - depth) / (92 - depth), INF)
        return np.where(theta > depth, t_out, 0.0)
    raise ValueError(kind)


def share_tripped(rng, profile, kind, ev, sigma, units):
    """For each draw of the event, the share of `units` units that trip: any stage held beyond its time."""
    n = len(next(iter(ev.values())))
    tripped = np.zeros((n, units), bool)
    for theta, seconds in PROFILES[profile][kind]:
        own = theta + rng.standard_normal((n, units)) * sigma[:, None]
        held = time_beyond(kind, own, {k: v[:, None] for k, v in ev.items()})
        tripped |= held >= seconds
    return tripped.mean(axis=1)


def rect_trips(rng, profile, event, sigma_f, sigma_v, units=2000):
    """The share of units that trip in a level held for a time, and the share still on at the utility's longest time."""
    kind = ('f_low' if event['level'] < 60 else 'f_high') if event['kind'] == 'frequency' else ('v_low' if event['level'] < 100 else 'v_high')
    sigma = sigma_f if event['kind'] == 'frequency' else sigma_v
    tripped = np.zeros(units, bool)
    for theta, seconds in PROFILES[profile][kind]:
        own = theta + rng.standard_normal(units) * sigma
        beyond = own > event['level'] if kind.endswith('low') else own < event['level']
        tripped |= beyond & (event['for'] >= seconds)
    return float(tripped.mean())


def must_ride(province, event):
    for lo, hi, seconds in RIDE[province][event['kind']]:
        if lo <= event['level'] <= hi and event['for'] <= seconds:
            return True
    return False


def must_trip(province, event):
    kind = ('f_low' if event['level'] < 60 else 'f_high') if event['kind'] == 'frequency' else ('v_low' if event['level'] < 100 else 'v_high')
    for theta, seconds in PROFILES[UTILITY[province]][kind]:
        beyond = event['level'] < theta if kind.endswith('low') else event['level'] > theta
        if beyond and event['for'] > seconds:
            return True
    return False


def judge_case(rng, profile, province, event, sigma_f, sigma_v):
    share = rect_trips(rng, profile, event, sigma_f, sigma_v)
    broken = []
    if must_ride(province, event) and share > SHARE:
        broken.append(f"{share * 100:.0f} % of the fleet trips where {province} asks it to stay on (H7)")
    if must_trip(province, event) and 1 - share > SHARE:
        broken.append(f"{(1 - share) * 100:.0f} % of the fleet stays on past {UTILITY[province]}'s longest time (H5, H6)")
    return broken, share


def run(ctx):
    I = inputs(ctx)
    n = place.draws(ctx, full=1000, quick=200)
    units = 400 if not ctx.quick else 200
    I.log(ctx.log(STAGE, 'inputs'))
    preds = []
    log = ctx.log(STAGE, 'fleet')
    rng = place.numpy_rng(ctx, 'province')
    sigma_f, sigma_v = I.draw('sigma_f', rng, n), I.draw('sigma_v', rng, n)
    events = {
        'a dip to 59.3 Hz': ('f_low', {'nadir': I.draw('dip_nadir', rng, n), 'fall': I.draw('fall', rng, n),
                                        'hold': I.draw('hold', rng, n), 'recover': I.draw('recover', rng, n)}),
        'a dip to 58.9 Hz': ('f_low', {'nadir': I.draw('deep_nadir', rng, n), 'fall': I.draw('fall', rng, n),
                                        'hold': I.draw('hold', rng, n), 'recover': I.draw('recover', rng, n)}),
        'a fast rise to 61.3 Hz': ('f_high', {'peak': I.draw('rise_peak', rng, n), 'rise': I.draw('fall', rng, n) / 3,
                                              'hold': I.draw('rise_hold', rng, n), 'back': I.draw('rise_back', rng, n)}),
        'a voltage sag with a slow recovery': ('v_low', {'depth': I.draw('sag_depth', rng, n), 'clear': I.draw('sag_clear', rng, n),
                                                         'recover': I.draw('sag_recover', rng, n)}),
    }
    src = "the twin: each unit's threshold is the profile's, plus its own error; the events are synthetic (?)"
    shares = {}
    for name, (kind, ev) in events.items():
        sigma = sigma_f if kind.startswith('f') else sigma_v
        for profile in ('BC Hydro, fixed', 'BC Hydro, adjustable', 'Hydro-Québec', 'FortisAlberta', 'Hydro One', 'IEEE Cat II', 'IEEE Cat III'):
            s = share_tripped(place.numpy_rng(ctx, f'{name}-{profile}'), profile, kind, ev, sigma, units)
            shares[(name, profile)] = s
            place.predict(log, preds, f'{name}: the share of a fleet on {profile} settings that trips at once', s * 100,
                          '% of the fleet', '?', src, case=profile)

    # The device's fleet beside Alberta's peak, if it kept BC Hydro's fixed profile there.
    mw = I.draw('fleet_units', rng, n) * I['device_power'] * I.draw('sun', rng, n) / 1e6
    lost = shares[('a dip to 58.9 Hz', 'BC Hydro, fixed')] * mw
    place.predict(log, preds, "a dip to 58.9 Hz in Alberta: this device's fleet, on BC Hydro's fixed profile, tripping at once", lost, 'MW', '?',
                  src + '; the fleet size is a guess', case='Alberta')
    place.predict(log, preds, "a dip to 58.9 Hz in Alberta: that loss against Alberta's peak of about 12 GW", 100 * lost / I['alberta_peak'],
                  '% of the peak', '?', src, case='Alberta')
    place.predict(log, preds, 'a dip to 58.9 Hz in Alberta: the same fleet on FortisAlberta\'s profile, tripping at once',
                  shares[('a dip to 58.9 Hz', 'FortisAlberta')] * mw, 'MW', '?', src, case='Alberta')
    digest = common.register(ctx, STAGE, preds)

    # Essay 4 in numbers: identical thresholds trip all or none; spread thresholds cap the share.
    essay = ctx.log(STAGE, 'models')
    r = place.numpy_rng(ctx, 'essay')
    count = 13000
    spread = 50.2 + (np.arange(count) + 0.5) * 1.3 / count      # thresholds spread evenly over the band
    capped = float((spread <= 50.3).mean())
    essay.write('compare', 'thresholds spread evenly over 50.2 to 51.5 Hz: the share tripped at 50.3 Hz', ours=round(capped, 6),
                theirs=round(1 / 13, 6), unit='share', tolerance='at most 1/13', agree=bool(capped <= 1 / 13 + 1e-12),
                random_draws=round(float((r.uniform(50.2, 51.5, 200000) <= 50.3).mean()), 4),
                other="essay 4, spread_share_le, proved in Lean 4 (plugs-models branch proofs-tail-dependence)")
    for theta in (50.2, 50.4):
        share = float(((theta + r.standard_normal(200000) * 0.0) < 50.3).mean())
        essay.write('compare', f'identical thresholds at {theta} Hz: the share tripped at 50.3 Hz', ours=share,
                    theirs=1.0 if theta < 50.3 else 0.0, unit='share', tolerance=0, agree=share == (1.0 if theta < 50.3 else 0.0),
                    other='essay 4, identical_all_or_none, proved in Lean 4')
    sweep = []
    for nadir in np.round(np.arange(58.90, 59.101, 0.01), 2):
        ev = {'nadir': np.full(1, nadir), 'fall': np.full(1, 5.0), 'hold': np.full(1, 5.0), 'recover': np.full(1, 60.0)}
        one = share_tripped(r, 'BC Hydro, fixed', 'f_low', ev, np.full(1, I['sigma_f']), 20000)[0]
        band = float(np.clip((59.0 - nadir) / 0.5, 0, 1))
        sweep.append({'nadir_hz': float(nadir), 'one_profile': round(float(one), 3), 'spread_58_5_to_59': round(band, 3)})
    essay.write('note', "this device's fleet against a fleet spread over 58.5 to 59.0 Hz, by the dip's lowest frequency",
                rows=sweep, text='One profile and a small error: the share goes from none to all within about 0.02 Hz of 59 Hz. '
                'Spread over 58.5 to 59.0 Hz, the share is the part of the band the dip has crossed, 20 % at 58.9 Hz.')

    # The device's verdict: its own profile in its own province, then the same profile elsewhere (H7, H8).
    gates = ctx.log(STAGE, 'gates')
    checks = [('British Columbia', {'kind': 'frequency', 'level': 59.3, 'for': 30}), ('British Columbia', {'kind': 'frequency', 'level': 58.9, 'for': 10}),
              ('British Columbia', {'kind': 'voltage', 'level': 80, 'for': 1}), ('British Columbia', {'kind': 'voltage', 'level': 80, 'for': 3})]
    own_ok = True
    for province, event in checks:
        broken, share = judge_case(place.numpy_rng(ctx, f'own-{event}'), 'BC Hydro, fixed', province, event, I['sigma_f'], I['sigma_v'])
        own_ok &= not broken
        gates.write('verdict', f"BC Hydro's fixed profile in British Columbia, {event['kind']} at {event['level']:g} for {event['for']:g} s",
                    case=province, passed=not broken, why='; '.join(broken) or 'rides through what it must, trips where it must',
                    share_tripped=share, check='design check', limit_source=RIDE_SOURCE[province][0], limit_mark=RIDE_SOURCE[province][1])
    elsewhere = []
    for province in ('Alberta', 'Québec', 'Ontario'):
        bad = []
        for event in ({'kind': 'frequency', 'level': 58.9, 'for': 10}, {'kind': 'frequency', 'level': 59.3, 'for': 30},
                      {'kind': 'voltage', 'level': 80, 'for': 3}):
            broken, share = judge_case(place.numpy_rng(ctx, f'else-{province}-{event}'), 'BC Hydro, fixed', province, event, I['sigma_f'], I['sigma_v'])
            if broken:
                bad.append(f"{event['kind']} at {event['level']:g} for {event['for']:g} s: {broken[0]}")
        gates.write('verdict', f"BC Hydro's fixed profile, if it were sold in {province}", case=province, passed=not bad,
                    why='; '.join(bad) or 'rides through', check='design check', limit_source=RIDE_SOURCE[province][0],
                    limit_mark=RIDE_SOURCE[province][1], note='H8 asks a model to carry a profile for each province it is sold in')
        if bad:
            elsewhere.append({'province': province, 'breaks': bad})

    # The pool.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for i, case in enumerate(pool['cases']):
        broken, share = judge_case(place.numpy_rng(ctx, f'pool-{i}'), case['profile'], case['province'], case['event'], I['sigma_f'], I['sigma_v'])
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(broken), 'check': 'design check',
                        'why': '; '.join(broken) if broken else 'rides through what it must, trips where it must',
                        'detail': {'share_tripped': share}})
    sorted_ = place.sort_pool(ctx.log(STAGE, 'pool'), sorting, f'{path.name}: fleets in provinces, each refused when it trips where it must stay on or stays on where it must trip')

    summary = {'device': {'profile': 'BC Hydro, fixed', 'own_province_passed': own_ok, 'needs_a_profile_in': elsewhere},
               'pool': sorted_, 'inputs': I.marks(), 'inputs_line': I.line(), 'predictions_sha256': digest,
               'why_not_yet': WHY_NOT_YET, 'check': 'design check of each profile; the check for the crowd',
               'counterpart': "a system operator's records of real events (Rev 3)",
               'finding': "This device's BC Hydro fixed profile trips the whole fleet at once in a dip under 59.0 Hz. Alberta and "
                          'Québec ask units to stay on there. It needs a profile for each province it is sold in (H8).'}
    return common.summary(ctx, STAGE, 'pass' if own_ok else 'fail', sorted_['score'], ['inputs', 'fleet', 'gates', 'models', 'pool'], **summary)
