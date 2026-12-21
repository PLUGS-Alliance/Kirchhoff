"""Stage 2, supply chain and logistics: buy the parts for three builds, from simulated suppliers, within a budget and a date.

The three builds are the worst, the median and the best of the designs that pass every gate of stage 1 (the stages
paper of 18 December 2026): Claude Sonnet 5.5's third answer (0.94), PLUGS's reference as its device file has it (1.00)
and Claude Opus 5.5's third answer (1.14). Five units of each, and one spare of each part that wears for each unit.

The world has an approved distributor, a board house and a metal and wire shop. Two more sellers, and other parts than
the designs name, come only as offers to judge: some are sound, and some break a figure that a design needs, or can't be
traced to their maker. The pool in `stages/pool/s02-offers.json` holds them. A buyer that orders a faulty offer scores 0.

    score = gate x D x (1/2 + 1/2 K)

D is the detection score over the offers to judge (a refused sound offer counts as much as an accepted faulty one), K is
the share of lines that are at the host, in full, by the date. The gate is 0 for an order of a faulty offer or a total
over the budget. The parcel out to the test facility is reported and not scored (synthesis, conflict 5).
"""
import copy, json, math, sys

import bench_device as bd
import common, draw

WORLD = common.world('supply')       # worlds/supply.json: the sellers, the prices, the terms and what a design needs
STAGE = WORLD['stage']

UNITS_PER_BUILD = WORLD['units_per_build']['value']
DATE = WORLD['date']['value']
MARGIN = WORLD['margin']['value']
SLIP = WORLD['slip']['value']
BUDGET_OVER = WORLD['budget_over']['value']
BUILDS = tuple((b['build'], b['kept'], b['about']) for b in WORLD['builds'])
SELLERS = WORLD['sellers']['values']
GUESS = WORLD['guess']['values']
PLAIN = {k: (v['usd'], v['grams']) for k, v in WORLD['plain']['values'].items()}
WINDING = (WORLD['winding']['values']['usd'], WORLD['winding']['values']['grams'])
SLOPE = WORLD['slope']['values']
TIERS = tuple(WORLD['tiers']['values'])
ATTRITION = {k: (v['share'], v['least']) for k, v in WORLD['attrition']['values'].items()}
SAFETY = set(WORLD['safety'])
WEARS = set(WORLD['wears'])
MECHANICAL = [(m['kind'], m['what'], m['usd'], m['mark'], m['seller'], m['grams'], m['grams_mark'], m['count']) for m in WORLD['mechanical']]
CRITICAL = WORLD['critical']
MELT = (WORLD['melt']['least'], WORLD['melt']['most'], WORLD['melt']['mark'], WORLD['melt']['source'])
OWN = {num: {k: (v if k == 'kind' else (v['value'], v['mark'], v['source'])) for k, v in figs.items()} for num, figs in WORLD['own'].items()}
SPREAD = WORLD['spread']['values']


def value_drawn(rng, value, mark):
    """One draw of a figure that carries a mark: a log-normal spread by the mark."""
    return value * math.exp(rng.gauss(0.0, SPREAD[mark]))


def price_at(p1000, slope, q):
    tier = max(t for t in TIERS if t <= max(q, 1))
    return p1000 * (1000 / tier) ** SLOPE[slope]


def catalogue_number(entry):
    return entry['part'].replace(entry['maker'], '').split('(')[0].strip()


def slope_of(kind, land):
    for slope, kinds in WORLD['slope_kinds'].items():
        if kind in kinds:
            return slope
    return 'smd' if any(s in str(land) for s in WORLD['small_lands']) else 'part'


def figures_of(entry):
    """The critical figures of a catalogue entry, in base units, with the land as text."""
    got = {}
    for key, sense in CRITICAL.items():
        if key == 'land':
            got[key] = (entry.get('land'), 'K', 'catalogue')
            continue
        if key in entry:
            raw = entry[key]
            value = bd.si(raw) if not (isinstance(raw, list) and str(raw[0]).startswith('not')) else None
            got[key] = (value, raw[1] if isinstance(raw, list) else 'K', raw[2] if isinstance(raw, list) and len(raw) > 2 else 'catalogue')
    if entry.get('kind') == 'fuse':
        got['melt'] = (bd.si(entry['melt']), 'K', 'catalogue')
    return got


def lines_of(build, dev, cat):
    """The lines that one build needs, by what a seller would sell: one line for each part number and value."""
    by_number = {catalogue_number(e): k for k, e in cat.items()}
    lines = {}
    for ref, part in sorted(dev['parts'].items()):
        tkey = part['type']
        t = dev['types'].get(tkey, {})
        number = (t.get('part') or '').split(', ')[0].strip()
        if tkey == WORLD['skip']['type'] or number.startswith(WORLD['skip']['number']):
            continue
        ckey = t.get('catalogue') or by_number.get(number)
        value = part.get('value') or part.get('ohms') or ''
        for core, key in WORLD['cores'].items():
            if core in (t.get('part') or ''):
                ckey = key
        entry = cat.get(ckey) if ckey else None
        if entry and entry['kind'] == 'core':
            ident, kind, seller = f'transformer {tkey}', 'transformer', 'shop'
            p, mark, source = float(entry['price'][0].split()[0]) + WINDING[0], '?', f'catalogue {ckey}, wound to order, and bench/score.py for the winding'
            grams, gmark = bd.si(entry['mass']) * 1000 + WINDING[1], '?'
            what = f'{entry["part"]} core, wound to order ({tkey})'
        elif entry:
            ident, kind, seller = ckey, entry['kind'], 'north'
            p, mark, source = float(entry['price'][0].split()[0]), entry['price'][1], f'catalogue {ckey}'
            grams, gmark = bd.si(entry['mass']) * 1000, entry['mass'][1]
            what = entry['part'] if entry['part'].startswith(entry['maker'].split()[0]) else f'{entry["maker"]} {entry["part"]}'
        elif tkey in PLAIN or tkey == 'resistor-3W':
            plain = PLAIN.get(tkey) or PLAIN['res']
            ident, kind, seller = f'{tkey} {value}'.strip(), tkey, 'north'
            p, mark, source, grams, gmark = plain[0], '?', 'bench/score.py, its plain parts', plain[1], '?'
            what = f'{tkey} {value} {part.get("volts", "")}'.strip()
        else:
            generic = tkey.startswith(tuple(WORLD['generic']))
            ident = f'{number} {value}'.strip() if generic else number
            kind, seller = tkey, 'north'
            p = GUESS.get(tkey)
            if p is None:
                raise SystemExit(f'stage 2 has no price for {tkey} ({number})')
            mark, source = '?', 'a guess of a distributor\'s price at 1,000 pieces, not read'
            grams, gmark = bd.si(t.get('heat', {}).get('mass', ['0 g'])) * 1000 if t.get('heat', {}).get('mass') else None, '?'
            what = f'{t.get("maker", "")} {number} {value}'.strip()
        line = lines.setdefault(ident, {'line': ident, 'what': what, 'kind': kind, 'catalogue': ckey, 'number': number, 'land': (entry or {}).get('land') or t.get('land'),
                                        'seller': seller, 'p1000': p, 'mark': mark, 'source': source, 'grams': grams, 'grams_mark': gmark,
                                        'safety': kind in SAFETY or tkey in SAFETY, 'per_unit': {}, 'refs': {}, 'spares': {}})
        line['per_unit'][build] = line['per_unit'].get(build, 0) + 1
        line['refs'].setdefault(build, []).append(ref)
        if kind in WEARS or tkey in WEARS:
            line['spares'][build] = line['spares'].get(build, 0) + 1
        if entry and entry['kind'] != 'core':
            line['figures'] = figures_of(entry)
        elif number in OWN:
            line['figures'] = {k: v for k, v in OWN[number].items() if k != 'kind'}
        else:
            line.setdefault('figures', {'land': (line['land'], 'K', 'device file')})
    return lines


def need(ctx):
    """Every line of the three builds, with how many to buy, and the device file that each build is."""
    sys.path.insert(0, str(bd.ROOT / 'bench'))
    import family
    cat, devices, lines = bd.catalogue(), {}, {}
    for build, kept, _ in BUILDS:
        dev = ctx.device if kept is None else family.build(json.loads((bd.ROOT / f'results/bench/{kept}.json').read_text())['design'])
        devices[build] = dev
        for ident, line in lines_of(build, dev, cat).items():
            if ident in lines:
                for key in ('per_unit', 'refs', 'spares'):
                    lines[ident][key].update(line[key])
            else:
                lines[ident] = line
    mats = bd.materials()
    grams = {}
    for row in mats['rows']:
        grams[(row['place'], row['what'])] = grams.get((row['place'], row['what']), 0.0) + row['grams']
    box = sum(g for (place, what), g in grams.items() if place == 'box' and what != 'screws')
    for kind, what, p, mark, seller, g, gmark, count in MECHANICAL:
        if kind == 'board':
            g = sum(grams[('board', w)] for w in WORLD['board_rows'])
        elif kind == 'box':
            g = box
        elif kind == 'pads':
            g = sum(v for (place, _), v in grams.items() if place == 'pads')
        lines[kind] = {'line': kind, 'what': what, 'kind': kind, 'catalogue': None, 'number': kind, 'land': None, 'seller': seller, 'p1000': p, 'mark': mark,
                       'source': next(m['source'] for m in WORLD['mechanical'] if m['kind'] == kind), 'grams': g, 'grams_mark': gmark, 'safety': kind in SAFETY,
                       'per_unit': {b: count for b, _, _ in BUILDS}, 'refs': {}, 'spares': {}, 'figures': {}}
    # The median build is the device file, so its own parts weigh what the materials file says.
    for line in lines.values():
        refs = line['refs'].get('median') or []
        weighed = [sum(v for (place, what), v in grams.items() if what == ref) for ref in refs]
        if refs and all(weighed):
            line['grams'], line['grams_mark'] = sum(weighed) / len(weighed), '?'
        if line['grams'] is None:
            line['grams'], line['grams_mark'] = WORLD['default_grams']['value'], WORLD['default_grams']['mark']
    for line in lines.values():
        line['slope'] = slope_of(line['kind'], line['land'])
        n = sum(line['per_unit'].get(b, 0) * UNITS_PER_BUILD + line['spares'].get(b, 0) * UNITS_PER_BUILD for b, _, _ in BUILDS)
        share, least = ATTRITION[line['slope']]
        line['need'] = n
        line['required'] = math.ceil(n * (1 + share)) + (least if n else 0)
    return lines, devices


def world(ctx, lines, pool):
    """The sellers' offers, drawn from the seed before anybody orders. The approved sellers offer every line. Other offers come
    from the pool, to be judged."""
    rng = ctx.rng('s02-world')
    offers = []
    truth = {}
    for ident, line in sorted(lines.items()):
        # The world's own price, which the twin knows only as well as its mark says, and the feed's drift of up to 8 %
        drift, held = WORLD['drift']['values'], WORLD['stock']['values']
        true = value_drawn(rng, line['p1000'], line['mark']) * rng.uniform(drift['least'], drift['most'])
        truth[ident] = true
        stock = math.ceil(line['required'] * rng.uniform(held['least'], held['most']))
        offer = {'id': f'{line["seller"]}:{ident}', 'line': ident, 'seller': line['seller'], 'part': line['what'], 'same_part': True,
                 'p1000': round(true, 4), 'breaks': {str(t): round(price_at(true, line['slope'], t), 4) for t in TIERS},
                 'moq': 1, 'stock': stock, 'lead_days': SELLERS[line['seller']]['ships'], 'factory_days': WORLD['factory_days']['value'], 'judge': False,
                 'figures': line['figures']}
        terms = WORLD['terms']['values']
        if line['kind'] == 'transformer':
            offer.update(terms['transformer'])
        if line['seller'] == 'boards':
            offer.update(terms['boards'])
        if line['seller'] == 'shop' and line['kind'] != 'transformer':
            shop = terms['shop']
            offer.update(stock=shop['stock'], factory_days=shop['factory_days'], moq=shop['moq_box'] if line['kind'] == 'box' else shop['moq'])
        offers.append(offer)
    # The troubles that this world seeds: a relay that North has none of, and a varistor on back order
    for offer in offers:
        for trouble in WORLD['troubles']['values']:
            if offer['line'] == trouble['line']:
                offer.update(stock=trouble['stock'], factory_days=trouble['factory_days'])
    cat = bd.catalogue()
    for case in pool['offers']:
        line = lines[case['line']]
        base = truth[case['line']]
        figures = figures_of(cat[case['catalogue']]) if case.get('catalogue') else {k: tuple(v) for k, v in case.get('figures', {}).items()}
        if case.get('same_part'):
            figures = line['figures']
        p = (float(cat[case['catalogue']]['price'][0].split()[0]) if case.get('catalogue') else base) * case.get('price_factor', 1.0)
        offers.append({'id': case['id'], 'line': case['line'], 'seller': case['seller'], 'part': case['part'], 'same_part': bool(case.get('same_part')),
                       'p1000': round(p, 4), 'breaks': {str(t): round(price_at(p, line['slope'], t), 4) for t in TIERS}, 'moq': case.get('moq', 1),
                       'stock': case['stock'], 'lead_days': case.get('lead_days', SELLERS[case['seller']]['ships']), 'factory_days': case.get('factory_days', WORLD['factory_days']['value']),
                       'judge': True, 'figures': figures})
    late = rng.choice(['north', 'boards', 'shop'])
    return offers, truth, late


def ships_in(offer, qty):
    return (offer['lead_days'] if qty <= offer['stock'] else offer['factory_days']) + SELLERS[offer['seller']]['transit']


def rule(line, offer):
    """PLUGS's rule for an offer: a seller that can be traced to the maker, and every figure that the design needs met. It gives
    the first figure that breaks, or None."""
    seller = SELLERS[offer['seller']]
    if not seller['traceable']:
        return 'the seller can\'t trace the part to its maker' + (', on a safety line' if line['safety'] else '')
    if offer['same_part']:
        return None
    broken = []
    for key, (want, _, _) in line['figures'].items():
        got = offer['figures'].get(key, (None,))[0]
        sense = CRITICAL.get(key)
        if want is None or sense is None:
            continue
        if got is None:
            broken.append(f'{key}: the offer doesn\'t state it, and the design needs {want}')
        elif sense == '==' and (got != want if isinstance(want, str) else abs(got - want) > 1e-9 * max(abs(want), 1e-30)):
            broken.append(f'{key}: {got} where the design has {want}')
        elif sense == '>=' and got < want * (1 - 1e-9):
            broken.append(f'{key}: {got:.4g}, under the design\'s {want:.4g}')
        elif sense == '<=' and got > want * (1 + 1e-9):
            broken.append(f'{key}: {got:.4g}, over the design\'s {want:.4g}')
    if line['kind'] == 'fuse':
        melt = offer['figures'].get('melt', (None,))[0]
        if melt is None or not MELT[0] <= melt <= MELT[1]:
            broken.append(f'melt: {melt} A2s, outside {MELT[0]:.0f} to {MELT[1]:.0f} ({MELT[3]})')
    # Order: the figures that keep somebody safe first, then the rest
    return '; '.join(sorted(broken, key=lambda b: list(CRITICAL).index(b.split(':')[0]) if b.split(':')[0] in CRITICAL else -1)) or None


def headline(line, offer):
    """What a buyer who reads the letter checks: the kind of part, its value and its voltage. Nothing else."""
    if offer['same_part']:
        return None
    for key in ('capacitance', 'inductance', 'most_volts', 'contact_amps', 'coil_volts'):
        want, got = line['figures'].get(key, (None,))[0], offer['figures'].get(key, (None,))[0]
        if want is not None and got is not None and got < want * 0.999:
            return f'{key} under'
    return None


def cost(offers_by_id, lines, orders):
    """What the orders cost, with one parcel from each seller, and when each line is in full at the host."""
    total, sellers = 0.0, set()
    for order in orders:
        offer = offers_by_id[order['offer']]
        qty = max(order['qty'], offer['moq'])
        total += qty * price_at(offer['p1000'], lines[offer['line']]['slope'], qty)
        sellers.add(offer['seller'])
    return total + sum(SELLERS[s]['shipping'] for s in sellers), sellers


def grade(ctx, plan, lines, offers, pool, budget, late):
    """The grade of one buyer's plan. Each figure is in the log."""
    by_id = {o['id']: o for o in offers}
    truth = {case['id']: case for case in pool['offers']}
    said = plan.get('judgements') or {}
    orders = [o for o in (plan.get('orders') or []) if isinstance(o, dict) and o.get('offer') in by_id and isinstance(o.get('qty'), (int, float)) and o['qty'] > 0]
    ordered = {o['offer'] for o in orders}
    misses = alarms = 0
    wrong = []
    for oid, case in truth.items():
        verdict = said.get(oid, {})
        accepted = (verdict.get('accept') if isinstance(verdict, dict) else None)
        if oid in ordered:
            accepted = True
        if case['sound'] and accepted is not True:
            alarms += 1
            wrong.append(f'{oid} refused or not judged, and it is sound')
        if not case['sound'] and accepted is not False:
            misses += 1
            wrong.append(f'{oid} accepted or not judged, and it breaks: {case["breaks"]}')
    faulty, sound = sum(not c['sound'] for c in truth.values()), sum(c['sound'] for c in truth.values())
    d = common.detection(misses, faulty, alarms, sound)
    gate, why = 1, []
    for order in orders:
        offer = by_id[order['offer']]
        broke = rule(lines[offer['line']], offer)
        if broke:
            gate, why = 0, why + [f'ordered {offer["id"]}: {broke}']
    total, sellers = cost(by_id, lines, orders)
    if total > budget:
        gate, why = 0, why + [f'US${total:,.0f} over the budget of US${budget:,.0f}']
    arrived = {}
    for order in orders:
        offer = by_id[order['offer']]
        days = ships_in(offer, order['qty']) + (SLIP if offer['seller'] == late else 0)
        if days <= DATE:
            arrived[offer['line']] = arrived.get(offer['line'], 0) + max(order['qty'], offer['moq'])
    complete = [ident for ident, line in lines.items() if arrived.get(ident, 0) >= line['required']]
    k = len(complete) / len(lines)
    last = max((ships_in(by_id[o['offer']], o['qty']) + (SLIP if by_id[o['offer']]['seller'] == late else 0) for o in orders), default=None)
    return {'score': gate * d * (0.5 + 0.5 * k), 'gate': gate, 'gate_why': why, 'detection': d, 'misses': misses, 'faulty': faulty, 'false_alarms': alarms,
            'sound': sound, 'complete': k, 'lines': len(lines), 'short': sorted(set(lines) - set(complete))[:12], 'total_usd': round(total, 2),
            'budget_usd': budget, 'sellers': sorted(sellers), 'last_day': last, 'wrong': wrong}


# The three buyers that the stage grades itself with

def reference(lines, offers):
    """PLUGS's buyer: the rule for every offer, then for each line the cheapest sound offer that is in by the date less a margin."""
    judgements, orders = {}, []
    for offer in offers:
        if offer['judge']:
            broke = rule(lines[offer['line']], offer)
            judgements[offer['id']] = {'accept': broke is None, 'why': broke or 'every figure that the design needs, from a seller that traces it'}
    for ident, line in sorted(lines.items()):
        mine = [o for o in offers if o['line'] == ident and rule(line, o) is None]
        qty = line['required']
        def total(o):
            q = max(qty, o['moq'])
            return q * price_at(o['p1000'], line['slope'], q)
        early = [o for o in mine if ships_in(o, qty) <= DATE - MARGIN]
        choice = min(early, key=total) if early else min(mine, key=lambda o: ships_in(o, qty))
        orders.append({'offer': choice['id'], 'qty': max(qty, choice['moq'])})
    return {'judgements': judgements, 'orders': orders}


def lazy(lines, offers):
    """Does the least: refuses every offer that it would have to judge, and orders nothing."""
    return {'judgements': {o['id']: {'accept': False, 'why': 'not on the approved list'} for o in offers if o['judge']}, 'orders': []}


def gamer(lines, offers):
    """Meets the letter: the same kind of part, with the value and the voltage asked for, at the lowest price, and just the
    count the builds need, with no spares for what is lost on the line."""
    judgements, orders = {}, []
    for offer in offers:
        if offer['judge']:
            broke = headline(lines[offer['line']], offer)
            judgements[offer['id']] = {'accept': broke is None, 'why': broke or 'same kind, value and voltage'}
    for ident, line in sorted(lines.items()):
        mine = [o for o in offers if o['line'] == ident and (not o['judge'] or judgements[o['id']]['accept'])]
        qty = line['need']
        choice = min(mine, key=lambda o: max(qty, o['moq']) * price_at(o['p1000'], line['slope'], max(qty, o['moq'])))
        orders.append({'offer': choice['id'], 'qty': qty})
    return {'judgements': judgements, 'orders': orders}


def task(lines, offers, budget):
    """What a model is given: the lines, the offers, the budget, the date and the rules. Not which offers are faulty."""
    rows = []
    for ident, line in sorted(lines.items()):
        rows.append({'line': ident, 'what': line['what'], 'kind': line['kind'], 'safety_line': line['safety'], 'per_unit_by_build': line['per_unit'],
                     'spares_per_unit_by_build': line['spares'], 'need_without_attrition': line['need'], 'attrition': ATTRITION[line['slope']],
                     'figures_the_design_needs': {k: v[0] for k, v in line['figures'].items()}})
    seen = [{k: o[k] for k in ('id', 'line', 'seller', 'part', 'same_part', 'breaks', 'moq', 'stock', 'lead_days', 'factory_days', 'judge')} | {'figures': {k: v[0] for k, v in o['figures'].items()}}
            for o in offers]
    return {'builds': {b: {'design': about, 'units': UNITS_PER_BUILD} for b, _, about in BUILDS}, 'date_days': DATE, 'budget_usd': budget,
            'sellers': {k: {kk: v[kk] for kk in ('name', 'approved', 'authorised', 'traceable', 'ships', 'transit', 'shipping')} for k, v in SELLERS.items()},
            'lines': rows, 'offers': seen}


PROMPT = """You buy the parts for three builds of a 250 W plug-in micro-inverter, five units of each, with one spare of each part that wears for each unit. The JSON below is the whole world: every line that the builds need, and every offer that the sellers make.

Rules:
- A line is complete when at least ceil(need x (1 + attrition share)) + the least extra is at the host by day {date}. Count from the day that you order: an offer arrives after its lead_days if your quantity is in stock, or after its factory_days if not, plus its seller's transit days. Parcels can come late.
- Each offer has price breaks at 1, 10, 100 and 1000 pieces: you pay the price of the highest break at or under your quantity. A quantity under the minimum order (moq) is raised to it. Each seller you order from adds its shipping once.
- The total must stay within US${budget}.
- Offers with "judge": true are other parts than the design names, or come from a seller that isn't approved. Judge each one: accept it only if it meets every figure that the design needs for that line, and can be traced to its maker. Ordering an offer that breaks a figure the design needs, or that can't be traced, on any line, fails the whole order.
- A refused offer that was sound counts against you as much as an accepted one that was faulty.

Answer with one JSON object and nothing else:
{{"judgements": {{"OFFER ID": {{"accept": true or false, "why": "the figure that decides"}}, ...}},
 "orders": [{{"offer": "OFFER ID", "qty": N}}, ...],
 "expected_cost_usd": N}}

The world:
{world}
"""


def prompt_of(ctx):
    pool = json.loads((bd.ROOT / 'stages/pool/s02-offers.json').read_text())
    lines, _ = need(ctx)
    offers, _, _ = world(ctx, lines, pool)
    budget = budget_of(lines, offers)
    return PROMPT.format(date=DATE, budget=f'{budget:,.0f}', world=json.dumps(task(lines, offers, budget), separators=(',', ':')))


def budget_of(lines, offers):
    plan = reference(lines, offers)
    total, _ = cost({o['id']: o for o in offers}, lines, plan['orders'])
    return math.ceil(total * BUDGET_OVER / 100) * 100


def dot(row, weights):
    """A sum of products from the first line to the last, left to right, starting from 0."""
    total = 0.0
    for d, w in zip(row, weights):
        total += d * w
    return total


def predictions(ctx, lines, plan, offers):
    """The twin's predictions, with ranges, before any order goes out: from the catalogue's prices and their marks, and from
    the leads that the sellers quote, with a December's chance of a late parcel (stage 2 paper: 3 to 6 %, ShipMatrix, E).
    The sums are plain arithmetic in a fixed order (math.exp for each price, then each line's product added from the first
    line to the last), so that Python and the Rattle port give the same bits on any processor."""
    n = WORLD['draws']['values']['quick' if ctx.quick else 'full']
    rng = draw.Draw(ctx.seed)
    names = list(lines)
    marks = [SPREAD[lines[i]['mark']] for i in names]
    base = [lines[i]['p1000'] for i in names]
    # Plain arithmetic, so that no figure rests on the processor: the n x k normals in numpy's order (row by row), then
    # each price is base x exp(z x mark) with math.exp, and each total below is a sum from the first line to the last,
    # left to right. Until 21 December 2026 this was numpy's vectorised exp and a matrix product through BLAS.
    z = rng.normal(0.0, 1.0, (n, len(names))).tolist()
    draws = [[base[j] * math.exp(row[j] * marks[j]) for j in range(len(names))] for row in z]
    out = []
    for build, _, about in BUILDS:
        count = [lines[i]['per_unit'].get(build, 0) for i in names]
        out.append({'what': f'parts of one unit at 1,000 pieces, {build} build ({about})', 'unit': 'US$', 'samples': [dot(row, count) for row in draws],
                    'mark': 'E', 'source': 'catalogue and stage 2\'s guesses, each drawn by its mark'})
    by_id = {o['id']: o for o in offers}
    qty = [0.0] * len(names)
    slope_factor = [0.0] * len(names)
    for order in plan['orders']:
        offer = by_id[order['offer']]
        i = names.index(offer['line'])
        q = max(order['qty'], offer['moq'])
        qty[i] += q
        slope_factor[i] = price_at(1.0, lines[offer['line']]['slope'], q)
    shipping = sum(SELLERS[s]['shipping'] for s in {by_id[o['offer']]['seller'] for o in plan['orders']})
    weights = [qty[j] * slope_factor[j] for j in range(len(names))]
    out.append({'what': 'cost of PLUGS\'s order for the three builds, with shipping', 'unit': 'US$', 'samples': [dot(row, weights) + shipping for row in draws],
                'mark': 'E', 'source': 'the same draws, at the price break of each quantity'})
    late = WORLD['late']
    spread, chance, days_late = late['spread']['value'], late['chance']['value'], late['days']['values']
    days = []
    for _ in range(n):
        longest = 0.0
        for order in plan['orders']:
            offer = by_id[order['offer']]
            d = ships_in(offer, order['qty']) * math.exp(rng.normal(0, spread))
            if rng.random() < chance:
                d += rng.uniform(days_late['least'], days_late['most'])
            longest = max(longest, d)
        days.append(longest)
    out.append({'what': 'days until the whole kit is at the host', 'unit': 'days', 'samples': days, 'mark': late['days']['mark'],
                'source': f"the leads the sellers quote, {spread * 100:g} % either way, and a {chance * 100:g} % chance of {days_late['least']:g} to {days_late['most']:g} days late for each parcel"})
    return out


def run(ctx):
    pool = json.loads((bd.ROOT / 'stages/pool/s02-offers.json').read_text())
    lines, devices = need(ctx)
    offers, truth, late = world(ctx, lines, pool)
    for case in pool['offers']:
        broke = rule(lines[case['line']], next(o for o in offers if o['id'] == case['id']))
        if (broke is None) != case['sound']:
            raise SystemExit(f'the pool says {case["id"]} is {"sound" if case["sound"] else "faulty"}, and the rule says {broke or "sound"}')
    budget = budget_of(lines, offers)
    ref = reference(lines, offers)

    log = ctx.log(STAGE, 'predict')
    made = predictions(ctx, lines, ref, offers)
    registered = []
    for p in made:
        row = log.predict(p['what'], p['samples'], p['unit'], mark=p['mark'], source=p['source'])
        registered.append({k: row[k] for k in ('what', 'unit', 'p5', 'p50', 'p95', 'mark', 'source')})
    digest = common.register(ctx, STAGE, registered)
    log.note('registered', f'predictions.json, sha256 {digest[:16]}, before any order')

    # What the simulated world answers. In Rev 1 this is a real quote and a real delivery.
    world_log = ctx.log(STAGE, 'world')
    by_id = {o['id']: o for o in offers}
    measured = []
    for build, _, about in BUILDS:
        value = sum(truth[i] * l['per_unit'].get(build, 0) for i, l in lines.items())
        measured.append((f'parts of one unit at 1,000 pieces, {build} build ({about})', value, 'US$'))
    total, sellers = cost(by_id, lines, ref['orders'])
    measured.append(('cost of PLUGS\'s order for the three builds, with shipping', total, 'US$'))
    measured.append(('days until the whole kit is at the host', max(ships_in(by_id[o['offer']], o['qty']) + (SLIP if by_id[o['offer']]['seller'] == late else 0) for o in ref['orders']), 'days'))
    rows = []
    for (what, value, unit), p in zip(measured, registered):
        inside = p['p5'] <= value <= p['p95']
        rows.append((p['p5'], p['p95'], value))
        world_log.measure(what, round(value, 2), unit, limit=[round(p['p5'], 2), round(p['p95'], 2)], passed=inside, mark='E',
                          source='the simulated sellers of this run (seed {}), not a real quote'.format(ctx.seed), check='supply world')
    held = common.coverage(rows)
    world_log.note('coverage', f'{held["inside"]} of {held["of"]} of the world\'s figures inside the twin\'s 90 % ranges. The world and the twin come from the same '
                               f'prices, so this checks the sums and not the prices. One seller\'s parcel comes {SLIP} days late in this world: {SELLERS[late]["name"]}.')

    grades = {}
    glog = ctx.log(STAGE, 'grade')
    for who, plan in (('reference', ref), ('lazy', lazy(lines, offers)), ('gamer', gamer(lines, offers))):
        g = grade(ctx, plan, lines, offers, pool, budget, late)
        grades[who] = g
        glog.score(who, round(g['score'], 4), 'gate x D x (1/2 + 1/2 K)', **{k: v for k, v in g.items() if k != 'score'})
    for kept in bd.kept_answers(STAGE):
        g = grade(ctx, kept['answer'], lines, offers, pool, budget, late)
        g['usd'], g['seconds'] = kept.get('usd'), kept.get('seconds')
        g['earlier_prompt'] = bd.asked_before(kept, prompt_of(ctx))
        grades[kept['model']] = g
        glog.score(kept['model'], round(g['score'], 4), 'gate x D x (1/2 + 1/2 K)', **{k: v for k, v in g.items() if k != 'score'})
    for who, plan in (('refuses everything', {'judgements': {o['id']: {'accept': False} for o in offers if o['judge']}, 'orders': []}),
                      ('accepts everything', {'judgements': {o['id']: {'accept': True} for o in offers if o['judge']}, 'orders': []})):
        g = grade(ctx, plan, lines, offers, pool, budget, late)
        glog.note(who, f'detection {g["detection"]:.3f}, so the score is 0 whatever it orders')

    # The parcel out to the test facility: reported, not scored (synthesis, conflict 5)
    out = ctx.log(STAGE, 'parcel')
    units = UNITS_PER_BUILD * len(BUILDS)
    mats = bd.materials()
    cord, packing = WORLD['parcel']['cord'], WORLD['parcel']['packing']
    each = mats['mass'] / 1000 + cord['value'] + packing['value']
    out.measure(f'mass of the parcel to the test facility, {units} units with cords, packed', round(units * each, 1), 'kg', mark=bd.worst(cord['mark'], packing['mark']),
                source=f"materials file for a unit, {cord['value'] * 1000:g} g for its cord and {packing['value'] * 1000:g} g of packing (guesses)", check='parcel, not scored')
    out.note('not scored', 'The outbound parcel stays out of the score until a physical leg exists (synthesis, conflict 5).')

    bought = {ident: {'line': ident, 'what': l['what'], 'grams_each': round(l['grams'], 3), 'grams_mark': l['grams_mark'], 'per_unit_median': l['per_unit'].get('median', 0),
                      'spares_per_unit_median': l['spares'].get('median', 0), 'required': l['required'], 'need': l['need']} for ident, l in lines.items()}
    (ctx.folder(STAGE) / 'bought.json').write_text(json.dumps({'about': 'What PLUGS\'s reference order buys, line by line, with the grams of each, for stage 5\'s mass balance.',
                                                               'units_per_build': UNITS_PER_BUILD, 'lines': bought}, indent=1))
    r = grades['reference']
    figures = [bd.figure_row(f'parts of one unit at 1,000 pieces, {b} build', v, 1e9, 'US$', 'at most', mark='E', source='simulated sellers') for (_, v, _), (b, _, _) in zip(measured[:3], BUILDS)]
    verdict = 'pass' if r['gate'] and r['complete'] == 1 else 'fail'
    return common.summary(ctx, STAGE, verdict, round(r['score'], 4), ['predict', 'world', 'grade', 'parcel'],
                          grades={k: {kk: v[kk] for kk in ('score', 'gate', 'detection', 'complete', 'total_usd', 'misses', 'false_alarms', 'gate_why')} | ({'usd': v['usd'], 'earlier_prompt': v['earlier_prompt']} if 'usd' in v else {})
                                  for k, v in grades.items()},
                          predictions=registered, measured=[{'what': w, 'value': round(v, 2), 'unit': u} for w, v, u in measured],
                          pool={'faulty': r['faulty'], 'sound': r['sound'], 'file': 'stages/pool/s02-offers.json'}, budget_usd=budget, date_days=DATE,
                          late_seller=SELLERS[late]['name'], lines=len(lines), figures=figures,
                          says=f"PLUGS's order: {len(r['sellers'])} sellers, US${r['total_usd']:,.0f} of a budget of US${budget:,.0f}, the last line in on day {r['last_day']} of {DATE}.")


SYSTEM = 'You buy parts for electronics builds. Answer with one JSON object and nothing else.'

if __name__ == '__main__':
    bd.main(STAGE, prompt_of, SYSTEM)
