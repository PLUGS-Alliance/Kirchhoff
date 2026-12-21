"""The materials check: what the device is made of, in grams, from its device file and its routed board.

    python3 materials/check.py DEVICE.json RESULTS_DIR [--out materials.json] [--count N]

The copper comes from the board itself: each side is drawn on a grid of 0.1 mm, so that copper which lies on copper counts
once. The box and what fills it come from the same figures that the heat station uses. Each part's materials are in
`parts.json`, and the minerals' lists, prices and recovery rates in `market.json`.

Each figure is K (read in a maker's document), E (worked out from one) or ? (a guess). Their errors add up as if they were
all wrong the same way, which is the careful way to add guesses: K 3 %, E 20 %, ? 50 %.
"""
import argparse, json, pathlib, re, sys
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'viewer'))
import model  # noqa: E402  the viewer's reader of a routed board

OFF = {'K': 0.03, 'E': 0.20, '?': 0.50}
GRID = 0.1      # mm
# Grams for each cubic centimetre. What is E is a handbook's figure for the stuff by name, not for this maker's.
DENSITY = {'copper': (8.96, 'K'), 'aluminium 6063': (2.70, 'K'), 'laminate': (1.85, 'E'), 'solder': (7.4, 'K'), 'silicone': (1.43, '?'), 'pad': (3.0, '?'), 'mask': (1.4, '?')}
GLASS = 0.60    # the glass in a laminate by mass, a guess. The rest is epoxy.
SOLDER = {'tin': 0.965, 'silver': 0.03, 'copper': 0.005}    # SAC305 by its name
PASTE = 0.5     # of a paste's volume that is metal
# What has no stream of its own: nobody takes it back as a material.
STREAMS = {
    'box': 'aluminium extrusion scrap', 'windings': 'copper and ferrite, by hand', 'board': 'circuit board to a copper smelter',
    'filling': None, 'pads': None, 'capacitors': 'aluminium, by hand',
}


def amount(text):
    """A length in mm, a share or a plain figure out of the device file."""
    if isinstance(text, list):
        text = text[0]
    value, unit = re.fullmatch(r'(-?[\d.]+) ?(.*)', text).groups()
    return float(value) * {'mm': 1.0, 'um': 1e-3, 'm': 1e3, '': 1.0}[unit]


class Pile:
    """Grams by place and by stuff, each with its mark and where it's from."""

    def __init__(self):
        self.rows = []

    def add(self, place, what, stuff, grams, mark, source):
        if grams < 0:
            raise ValueError(f'{what} has {grams} g of {stuff}')
        if grams:
            self.rows.append({'place': place, 'what': what, 'stuff': stuff, 'grams': grams, 'mark': mark, 'source': source})

    def by(self, key, keep=lambda row: True):
        made = {}
        for row in self.rows:
            if keep(row):
                cell = made.setdefault(row[key], {'grams': 0.0, 'off': 0.0, 'marks': {}})
                cell['grams'] += row['grams']
                cell['off'] += row['grams'] * OFF[row['mark']]
                cell['marks'][row['mark']] = cell['marks'].get(row['mark'], 0.0) + row['grams']
        return dict(sorted(made.items(), key=lambda item: -item[1]['grams']))


def draw(device, board):
    """Copper on both sides as a grid of true and false, the pads without a hole, and the holes."""
    wide, high = int(round(board['w'] / GRID)), int(round(board['h'] / GRID))
    sides = {'front': np.zeros((high, wide), bool), 'back': np.zeros((high, wide), bool)}
    xs, ys = (np.arange(wide) + 0.5) * GRID, (np.arange(high) + 0.5) * GRID

    def box(side, x0, y0, x1, y1):
        x0, x1, y0, y1 = min(x0, x1), max(x0, x1), min(y0, y1), max(y0, y1)
        i, j = np.searchsorted(xs, [x0, x1]), np.searchsorted(ys, [y0, y1])
        sides[side][j[0]:j[1], i[0]:i[1]] = True

    def line(side, x0, y0, x1, y1, width):
        r = width / 2
        i, j = np.searchsorted(xs, [min(x0, x1) - r, max(x0, x1) + r]), np.searchsorted(ys, [min(y0, y1) - r, max(y0, y1) + r])
        X, Y = np.meshgrid(xs[i[0]:i[1]], ys[j[0]:j[1]])
        dx, dy = x1 - x0, y1 - y0
        long = dx * dx + dy * dy
        t = np.clip(((X - x0) * dx + (Y - y0) * dy) / long, 0, 1) if long else 0
        sides[side][j[0]:j[1], i[0]:i[1]] |= (X - x0 - t * dx) ** 2 + (Y - y0 - t * dy) ** 2 <= r * r

    holes, paste, kinds = [], 0.0, {}
    for kind, _, args in board['copper']:
        kinds[kind] = kinds.get(kind, 0) + 1
        if kind == 'plate':
            box(args['side'], args['x0'], args['y0'], args['x1'], args['y1'])
        elif kind == 'track':
            line(args['side'], args['x0'], args['y0'], args['x1'], args['y1'], args['width'])
        elif kind == 'via':
            for side in sides:
                line(side, args['x'], args['y'], args['x'], args['y'], args['size'])
            holes.append((args['x'], args['y'], args['drill'], False))
        else:
            raise ValueError(f'the board has a {kind}, and this station cannot weigh one')
    pads = 0
    for ref, part in board['parts'].items():
        if ref not in board['places']:
            raise ValueError(f'{ref} has no place on the board')
        x, y, turned = board['places'][ref]
        for pad in device['lands'][device['types'][part['type']]['land']]['pads']:
            px, py, w, h = (amount(v) for v in pad[1:5])
            px, py = model.turn(px, py, turned)
            if turned // 90 % 2:
                w, h = h, w
            hole = amount(pad[5]) if len(pad) > 5 else 0.0
            pads += 1
            for side in ('front', 'back') if hole else ('front',):
                box(side, x + px - w / 2, y + py - h / 2, x + px + w / 2, y + py + h / 2)
            if hole:
                holes.append((x + px, y + py, hole, True))
            else:
                paste += w * h
    for x, y, drill, _ in holes:
        for side in sides:
            i, j = np.searchsorted(xs, [x - drill / 2, x + drill / 2]), np.searchsorted(ys, [y - drill / 2, y + drill / 2])
            X, Y = np.meshgrid(xs[i[0]:i[1]], ys[j[0]:j[1]])
            sides[side][j[0]:j[1], i[0]:i[1]] &= (X - x) ** 2 + (Y - y) ** 2 > drill * drill / 4
    return sides, paste, holes, {**kinds, 'pad': pads}


def weigh(device, board):
    """The whole device as a pile, with what was measured on the way."""
    pile, box = Pile(), device['box']
    sides, paste, holes, kinds = draw(device, board)
    thick, plating, base = amount(box['copper']), amount(box['plating']), amount(box['board'])
    flat = {side: float(grid.sum()) * GRID * GRID for side, grid in sides.items()}
    g = lambda mm3, stuff: mm3 / 1000 * DENSITY[stuff][0]
    for side, area in flat.items():
        pile.add('board', f'copper on the {side}', 'copper', g(area * thick, 'copper'), 'K', f'the routed board: {area / 100:.0f} cm2 of {thick * 1000:.0f} um')
    barrel = sum(np.pi * drill * plating * base for _, _, drill, _ in holes)
    pile.add('board', f'plating in {len(holes)} holes', 'copper', g(barrel, 'copper'), 'E', 'the routed board and box.plating')
    area = board['w'] * board['h']
    gone = sum(np.pi * d * d / 4 for _, _, d, _ in holes)
    for stuff, share in (('glass', GLASS), ('epoxy', 1 - GLASS)):
        pile.add('board', 'laminate', stuff, g((area - gone) * base, 'laminate') * share, 'E', 'box.board, and 60 % glass by mass, a guess')
    pile.add('board', 'solder mask', 'epoxy', g(2 * area * 0.02, 'mask'), '?', '20 um on both sides')
    stencil = amount(box['solder_thick'])
    joints = sum(0.785 * d * d * (1 - 0.64) * base + 0.5 * d * d for _, _, d, pin in holes if pin)     # a pin fills 0.8 of its hole's width, and a fillet stands round it
    for stuff, share in SOLDER.items():
        pile.add('board', 'solder under the parts', stuff, g(paste * stencil, 'solder') * share, 'E', f'{paste / 100:.1f} cm2 of pads at box.solder_thick, as SAC305')
        pile.add('board', 'solder in the pins\' holes', stuff, g(joints, 'solder') * share, '?', 'the pins\' holes')

    # The parts.
    table, filled, tall = json.loads((HERE / 'parts.json').read_text()), 0.0, 0.0
    for ref, part in sorted(board['parts'].items()):
        if part['type'] not in table:
            raise ValueError(f'parts.json has no {part["type"]}, which {ref} is')
        entry, land = table[part['type']], device['lands'][device['types'][part['type']]['land']]
        x0, y0, x1, y1 = (amount(v) for v in land['body'])
        filled += (x1 - x0) * (y1 - y0) * amount(land['height']) * (0.785 if land is device['lands'].get('radial-18') else 1.0)
        tall = max(tall, amount(land['height']))
        place = {'bulk': 'capacitors', 'flyback': 'windings', 'flyback-sense': 'windings', 'choke': 'windings', 'coil': 'windings'}.get(part['type'], 'board')
        for stuff, (mg, mark, source) in entry['materials'].items():
            pile.add(place, ref, stuff, mg / 1000, mark, source)

    # The box, from the figures of the heat station: a floor, a lid and four walls.
    side, wall = amount(box['side']), amount(box['wall'])
    inside = (board['w'] + 2 * side, board['h'] + 2 * side, amount(box['below']) + base + tall + amount(box['above']))
    shell = np.prod([d + 2 * wall for d in inside]) - np.prod(inside)
    pile.add('box', 'walls, floor and lid', 'aluminium', g(shell, 'aluminium 6063'), 'E', f'{inside[0]:.0f} x {inside[1]:.0f} x {inside[2]:.0f} mm inside, walls of {wall:.0f} mm')
    if 'case' in device:
        case, outer = device['case'], (inside[0] + 2 * wall, inside[1] + 2 * wall)
        rim = 2 * ((outer[0] + 2 * amount(case['flange'])) * (outer[1] + 2 * amount(case['flange'])) - outer[0] * outer[1]) * amount(case['rim'])
        pile.add('box', 'the rims that the lid is screwed to', 'aluminium', g(rim, 'aluminium 6063'), 'E', 'case.flange and case.rim')
        pile.add('box', 'screws', 'iron', float(case['screws'][0].split()[0]) * float(case['screw'][0].split()[0]), 'E', 'case.screws')
    blocks = block_area(device, board, box['blocks']['parts'] + box['blocks'].get('floor', []))
    gap = amount(box['blocks']['gap'])
    pile.add('box', 'blocks on the floor', 'aluminium', g(blocks * (amount(box['below']) - gap), 'aluminium 6063'), 'E', f'{blocks / 100:.0f} cm2')
    pile.add('pads', 'pads on the blocks', 'silicone pad', g(blocks * gap, 'pad'), '?', 'box.blocks.gap')
    lids = 0.0
    for ref in box['blocks'].get('lid', []):
        land = device['lands'][device['types'][board['parts'][ref]['type']]['land']]
        x0, y0, x1, y1 = (amount(v) for v in land['body'])
        own, drop = (x1 - x0) * (y1 - y0), tall + amount(box['above']) - amount(land['height']) - gap
        lids += own * (drop + gap)
        pile.add('box', f'a block from the lid to {ref}', 'aluminium', g(own * max(drop, 0), 'aluminium 6063'), 'E', 'the lid\'s height over the part')
        pile.add('pads', f'a pad on {ref}', 'silicone pad', g(own * gap, 'pad'), '?', 'box.blocks.gap')
    space = np.prod(inside) - area * base - filled - blocks * amount(box['below']) - lids
    potted = float(box['potting'][0].split()[0]) > 0.1
    if potted:
        pile.add('filling', 'silicone that fills the box', 'silicone', g(space, 'silicone'), '?', f'{space / 1000:.0f} cm3 that nothing else takes')
    measured = {'copper_area_cm2': {k: round(v / 100, 1) for k, v in flat.items()}, 'board_cm2': area / 100, 'holes': len(holes), 'copper_drawn': kinds,
                'inside_mm': [round(float(d), 1) for d in inside], 'free_cm3': round(float(space) / 1000, 1), 'potted': potted}
    return pile, measured


def block_area(device, board, refs):
    """What the blocks on the floor cover: round each part, and clear of every pin. The heat station makes them the same way."""
    grid, cell = np.zeros((int(board['h'] / 0.5), int(board['w'] / 0.5)), bool), 0.5
    xs, ys = (np.arange(grid.shape[1]) + 0.5) * cell, (np.arange(grid.shape[0]) + 0.5) * cell
    around, clear = amount(device['box']['blocks']['around']), amount(device['box']['blocks']['clear'])

    def span(x0, y0, x1, y1):
        i, j = np.searchsorted(xs, [x0, x1]), np.searchsorted(ys, [y0, y1])
        return slice(*j), slice(*i)

    def of(ref):
        x, y, turned = board['places'][ref]
        return x, y, turned, device['lands'][device['types'][board['parts'][ref]['type']]['land']]
    for ref in refs:
        x, y, turned, land = of(ref)
        corners = [amount(v) for v in land['body']]
        a, b = model.turn(corners[0], corners[1], turned), model.turn(corners[2], corners[3], turned)
        grid[span(x + min(a[0], b[0]) - around, y + min(a[1], b[1]) - around, x + max(a[0], b[0]) + around, y + max(a[1], b[1]) + around)] = True
    for ref in board['places']:
        x, y, turned, land = of(ref)
        for pad in land['pads']:
            if len(pad) > 5:
                px, py = model.turn(amount(pad[1]), amount(pad[2]), turned)
                w, h = amount(pad[3]), amount(pad[4])
                if turned // 90 % 2:
                    w, h = h, w
                grid[span(x + px - w / 2 - clear, y + py - h / 2 - clear, x + px + w / 2 + clear, y + py + h / 2 + clear)] = False
    return float(grid.sum()) * cell * cell


METALS = ('copper', 'aluminium', 'iron', 'tin', 'silver', 'gold', 'palladium', 'nickel', 'zinc', 'manganese', 'cobalt', 'bismuth', 'antimony', 'gallium', 'silicon',
          'titanium', 'barium', 'tantalum', 'tungsten', 'lead', 'ruthenium', 'chromium', 'indium', 'phosphorus', 'molybdenum', 'vanadium')


def critical(market):
    """Each element that is on a list, and on which. A list names ores and groups, so a few names are matched by hand."""
    other = {'aluminium': ('aluminum', 'bauxite', 'aluminium'), 'silicon': ('silicon metal', 'silicon'), 'palladium': ('palladium', 'platinum group metals', 'platinum group'), 'ruthenium': ('ruthenium', 'platinum group'),
             'barium': ('barite', 'baryte'), 'phosphorus': ('phosphorus', 'phosphate'), 'titanium': ('titanium',), 'iron': ()}
    made = {}
    for name, entry in market['lists'].items():
        said = [m.lower() for m in entry['minerals']]
        for metal in METALS:
            if any(any(re.match(rf'{re.escape(word)}\b', m) for m in said) for word in other.get(metal, (metal,))):
                made.setdefault(metal, []).append(name)
    return made


def worth(pile, market, potted):
    """What the metals are worth, and what a recycler could be paid today. Canadian dollars for one device."""
    rate = market['prices']['usd_cad']
    rate = rate.get('rate') or rate.get('value') or rate.get('usd_per_kg')
    rows, totals = [], pile.by('stuff')
    for metal in METALS:
        if metal in totals and metal in market['prices'] and 'usd_per_kg' in market['prices'][metal]:
            price, grams = market['prices'][metal], totals[metal]['grams']
            share = market['recovery'].get(metal, {}).get('share')
            rows.append({'metal': metal, 'grams': grams, 'cad': grams / 1000 * price['usd_per_kg'] * rate, 'share': share, 'cad_back': grams / 1000 * price['usd_per_kg'] * rate * share if share is not None else None, 'price_mark': price['mark'], 'date': price['date']})
    places = {place: cell['grams'] for place, cell in pile.by('place').items()}
    scrap = {'box': 'Aluminium extrusion scrap, Canada', 'windings': 'Copper transformer scrap', 'board': 'Circuit boards, low grade'}
    paid = []
    for place, words in scrap.items():
        entry = next(s for s in market['scrap'] if s['what'].startswith(words))
        paid.append({'place': place, 'grams': places.get(place, 0.0), 'as': entry['what'], 'cad': places.get(place, 0.0) / 1000 * entry['usd_per_kg'] * rate, 'date': entry['date'], 'mark': entry['mark'], 'url': entry['url'], 'reached': not potted or place == 'box'})
    return rows, paid, rate


def main():
    ask = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ask.add_argument('device', type=pathlib.Path)
    ask.add_argument('results', type=pathlib.Path)
    ask.add_argument('--out', type=pathlib.Path)
    ask.add_argument('--count', type=float, default=1e6, help='how many devices the sum at the end is for')
    ask.add_argument('--before', type=pathlib.Path, help='what this station said of an earlier design, to put beside it')
    said = ask.parse_args()
    device = json.loads(said.device.read_text())
    board = model.replay(model.read_lines(said.results / 'board.jsonl'))
    if set(board['parts']) != set(device['parts']):
        raise SystemExit('the board has other parts than the device file: ' + ' '.join(sorted(set(board['parts']) ^ set(device['parts']))))
    market = json.loads((HERE / 'market.json').read_text())
    pile, measured = weigh(device, board)
    result = report(device, pile, measured, market, said.count)
    if said.before:
        old = json.loads(said.before.read_text())
        result['before'] = f'Before this, silicone filled the box: {old["mass"] / 1000:.1f} kg, and {old["stream"]["share"]:.0%} of it had a place to go.' if old['measured']['potted'] and not measured['potted'] else ''
    if said.out:
        said.out.write_text(json.dumps(result, indent=1) + '\n')
    tell(result)


def report(device, pile, measured, market, count=1e6):
    lists = critical(market)
    total = sum(row['grams'] for row in pile.rows)
    cell = lambda c: {'grams': round(c['grams'], 4), 'least': round(c['grams'] - c['off'], 4), 'most': round(c['grams'] + c['off'], 4), 'marks': {k: round(v, 4) for k, v in sorted(c['marks'].items())}}
    stuffs = {k: cell(v) for k, v in pile.by('stuff').items()}
    metals = {k: {**v, 'lists': lists.get(k, []), 'most_in': [{'what': w, 'grams': round(c['grams'], 4)} for w, c in list(pile.by('what', lambda row, k=k: row['stuff'] == k).items())[:4]]} for k, v in stuffs.items() if k in METALS}
    rows, paid, rate = worth(pile, market, measured['potted'])
    places = {k: {**cell(v), 'stream': STREAMS.get(k)} for k, v in pile.by('place').items()}
    reached = [place for place in places if STREAMS.get(place) and (not measured['potted'] or place == 'box')]
    watts = float(device['rating']['power'][0].split()[0])
    return {
        'device': device['name'], 'about': 'Grams in one device. K is read from a maker, E worked out, ? a guess. least and most add the errors up as if all were wrong the same way.',
        'mass': round(total, 1), 'count': len(stuffs), 'measured': measured, 'places': places, 'stuffs': stuffs, 'metals': metals,
        'sure': {mark: round(sum(row['grams'] for row in pile.rows if row['mark'] == mark) / total, 4) for mark in OFF},
        'critical': {name: {'list': entry['name'], 'date': entry['date'], 'url': entry['url'], 'grams': round(sum(v['grams'] for k, v in metals.items() if name in v['lists']), 2), 'metals': [k for k, v in metals.items() if name in v['lists']]} for name, entry in market['lists'].items()},
        'stream': {'share': round(sum(places[p]['grams'] for p in reached) / total, 4), 'places': reached, 'if_it_opens': round(sum(v['grams'] for v in places.values() if v['stream']) / total, 4)},
        'worth': {'rate': rate, 'metals': [{k: (round(v, 4) if isinstance(v, float) else v) for k, v in row.items()} for row in rows], 'paid': [{k: (round(v, 4) if isinstance(v, float) else v) for k, v in row.items()} for row in paid],
                  'metals_cad': round(sum(r['cad'] for r in rows), 2), 'paid_cad': round(sum(p['cad'] for p in paid if p['reached']), 2), 'paid_if_it_opens_cad': round(sum(p['cad'] for p in paid), 2)},
        # For a home, a feeder or a country: multiply by a count of devices. Nothing here depends on how many there are.
        'per': {'device': 1, 'watts': watts, 'grams_per_watt': {k: round(v['grams'] / watts, 6) for k, v in metals.items()}},
        'fleet': {'count': count, 'tonnes': {k: round(v['grams'] * count / 1e6, 3) for k, v in metals.items()}},
        'rows': [{**row, 'grams': round(row['grams'], 6)} for row in pile.rows],
    }


def tell(r):
    print(f'materials: {r["mass"]:.0f} g. {r["sure"]["K"]:.0%} of it is known, {r["sure"]["E"]:.0%} worked out and {r["sure"]["?"]:.0%} guessed')
    for place, v in r['places'].items():
        print(f'  {place:11} {v["grams"]:8.1f} g ({v["least"]:.0f} to {v["most"]:.0f})  {v["stream"] or "no stream"}')
    for metal, v in r['metals'].items():
        print(f'  {metal:11} {v["grams"]:9.3f} g ({v["least"]:.3g} to {v["most"]:.3g})  {" ".join(v["lists"]) or "on no list"}  most in {", ".join(w["what"] for w in v["most_in"][:3])}')
    print(f'  {r["stream"]["share"]:.0%} of the mass has a stream as it is, and {r["stream"]["if_it_opens"]:.0%} if the box can be opened')
    print(f'  metals at market price: {r["worth"]["metals_cad"]:.2f} CAD. Scrap today: {r["worth"]["paid_cad"]:.2f} CAD, and {r["worth"]["paid_if_it_opens_cad"]:.2f} if it opens')


if __name__ == '__main__':
    main()
