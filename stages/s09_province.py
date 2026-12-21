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

PROVINCE = place.place_file('province')
STAGE = PROVINCE['stage']
WHY_NOT_YET = PROVINCE['why_not_yet']

INF = math.inf
SHARE = PROVINCE['share']['value']

# The Specification's settings_by_utility, the planted fleets' profiles, and what each province asks a unit to ride
# through: facts, in places/province.json.
PROFILES = PROVINCE['profiles']
UTILITY = PROVINCE['utility']
RIDE = {prov: {kind: [(lo, hi, INF if sec is None else sec) for lo, hi, sec in bands] for kind, bands in r.items()}
        for prov, r in PROVINCE['ride'].items()}
RIDE_SOURCE = {prov: tuple(v) for prov, v in PROVINCE['ride_source'].items()}


def inputs(ctx):
    return place.Inputs.load('province', ctx.device)


def event_words(event):
    """An event in plain words, as a salt and in a verdict: 'frequency at 59.3 for 30 s'."""
    return f"{event['kind']} at {event['level']:g} for {event['for']:g} s"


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
    rng = place.stream(ctx, 'province')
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
            s = share_tripped(place.stream(ctx, f'{name}-{profile}'), profile, kind, ev, sigma, units)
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
    r = place.stream(ctx, 'essay')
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
    for nadir in [(5890 + k) / 100 for k in range(21)]:      # 58.90 to 59.10 Hz
        ev = {'nadir': np.full(1, nadir), 'fall': np.full(1, 5.0), 'hold': np.full(1, 5.0), 'recover': np.full(1, 60.0)}
        one = share_tripped(r, 'BC Hydro, fixed', 'f_low', ev, np.full(1, I['sigma_f']), 20000)[0]
        band = float(np.clip((59.0 - nadir) / 0.5, 0, 1))
        sweep.append({'nadir_hz': nadir, 'one_profile': round(float(one), 3), 'spread_58_5_to_59': round(band, 3)})
    essay.write('note', "this device's fleet against a fleet spread over 58.5 to 59.0 Hz, by the dip's lowest frequency",
                rows=sweep, text='One profile and a small error: the share goes from none to all within about 0.02 Hz of 59 Hz. '
                'Spread over 58.5 to 59.0 Hz, the share is the part of the band the dip has crossed, 20 % at 58.9 Hz.')

    # The device's verdict: its own profile in its own province, then the same profile elsewhere (H7, H8).
    gates = ctx.log(STAGE, 'gates')
    checks = [(c['province'], c['event']) for c in PROVINCE['device_checks']]
    own_ok = True
    for province, event in checks:
        broken, share = judge_case(place.stream(ctx, f'own-{event_words(event)}'), 'BC Hydro, fixed', province, event, I['sigma_f'], I['sigma_v'])
        own_ok &= not broken
        gates.write('verdict', f"BC Hydro's fixed profile in British Columbia, {event_words(event)}",
                    case=province, passed=not broken, why='; '.join(broken) or 'rides through what it must, trips where it must',
                    share_tripped=share, check='design check', limit_source=RIDE_SOURCE[province][0], limit_mark=RIDE_SOURCE[province][1])
    elsewhere = []
    for province in PROVINCE['elsewhere']['provinces']:
        bad = []
        for event in PROVINCE['elsewhere']['events']:
            broken, share = judge_case(place.stream(ctx, f'else-{province}-{event_words(event)}'), 'BC Hydro, fixed', province, event, I['sigma_f'], I['sigma_v'])
            if broken:
                bad.append(f"{event_words(event)}: {broken[0]}")
        gates.write('verdict', f"BC Hydro's fixed profile, if it were sold in {province}", case=province, passed=not bad,
                    why='; '.join(bad) or 'rides through', check='design check', limit_source=RIDE_SOURCE[province][0],
                    limit_mark=RIDE_SOURCE[province][1], note='H8 asks a model to carry a profile for each province it is sold in')
        if bad:
            elsewhere.append({'province': province, 'breaks': bad})

    # The pool.
    pool, path = place.load_pool(STAGE)
    sorting = []
    for i, case in enumerate(pool['cases']):
        broken, share = judge_case(place.stream(ctx, f'pool-{i}'), case['profile'], case['province'], case['event'], I['sigma_f'], I['sigma_v'])
        sorting.append({'case': case['case'], 'faulty': case['faulty'], 'refused': bool(broken), 'check': 'design check',
                        'why': '; '.join(broken) if broken else 'rides through what it must, trips where it must',
                        'detail': {'share_tripped': share}})
    sorted_ = place.sort_pool(ctx.log(STAGE, 'pool'), sorting, f'{path.name}: fleets in provinces, each refused when it trips where it must stay on or stays on where it must trip')

    summary = {'device': {'profile': 'BC Hydro, fixed', 'own_province_passed': own_ok, 'needs_a_profile_in': elsewhere},
               'pool': sorted_, 'inputs': I.marks(), 'inputs_line': I.line(), 'predictions_sha256': digest,
               'why_not_yet': WHY_NOT_YET, 'check': 'design check of each profile; the check for the crowd',
               'counterpart': "a system operator's records of real events (Rev 3)",
               'place_file': place.file_line('province'),
               'finding': "This device's BC Hydro fixed profile trips the whole fleet at once in a dip under 59.0 Hz. Alberta and "
                          'Québec ask units to stay on there. It needs a profile for each province it is sold in (H8).'}
    return common.summary(ctx, STAGE, 'pass' if own_ok else 'fail', sorted_['score'], ['inputs', 'fleet', 'gates', 'models', 'pool'], **summary)
