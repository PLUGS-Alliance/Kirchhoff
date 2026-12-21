"""Whether the materials check weighs what is there. No simulation, a few seconds.

    python3 materials/test.py
"""
import copy, json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / 'viewer')]
import add, check as station, model

DEVICE = json.loads((HERE.parent / 'devices/micro-inverter.json').read_text())
BOARD = model.replay(model.read_lines(HERE.parent / 'results/micro-inverter/board.jsonl'))
PARTS, MARKET = (json.loads((HERE / name).read_text()) for name in ('parts.json', 'market.json'))


def small_board(*copper):
    """A board of 10 x 10 mm with one resistor and what else is asked."""
    ref = next(r for r, p in DEVICE['parts'].items() if p['type'] == 'chip-1206')
    return {'w': 10, 'h': 10, 'places': {ref: (5, 5, 0)}, 'parts': {ref: BOARD['parts'][ref]}, 'copper': list(copper)}


def plate(x0, y0, x1, y1, side='front'):
    return ('plate', 'p', {'net': 'A', 'x0': x0, 'y0': y0, 'x1': x1, 'y1': y1, 'side': side})


def copper_counts_once():
    bare = station.draw(DEVICE, small_board())[0]['back'].sum()
    one = station.draw(DEVICE, small_board(plate(0, 0, 4, 4, 'back')))[0]['back'].sum()
    two = station.draw(DEVICE, small_board(plate(0, 0, 4, 4, 'back'), plate(2, 2, 4, 4, 'back')))[0]['back'].sum()
    assert bare == 0 and abs(one * station.GRID ** 2 - 16) < 1e-9 and two == one, (bare, one, two)


def the_board_agrees_with_another_count():
    """Shapely's union of the same shapes gave 46.4 and 13.3 cm2 on 20 December 2026."""
    sides = station.draw(DEVICE, BOARD)[0]
    for side, other in (('front', 46.4), ('back', 13.3)):
        area = sides[side].sum() * station.GRID ** 2 / 100
        assert abs(area / other - 1) < 0.03, (side, area)


def each_part_closes():
    for kind, entry in PARTS.items():
        total = sum(v[0] for v in entry['materials'].values())
        # A place on the board with nothing fitted weighs nothing, and holds nothing.
        assert abs(total - entry['mass_mg'][0]) <= 0.05 * entry['mass_mg'][0], (kind, total, entry['mass_mg'])
        assert all(v[0] >= 0 and v[1] in station.OFF and v[2] for v in entry['materials'].values()), kind


def each_kind_is_there():
    assert not {p['type'] for p in DEVICE['parts'].values()} - set(PARTS)
    device = copy.deepcopy(DEVICE)
    ref = next(iter(BOARD['places']))
    board = {**BOARD, 'parts': {**BOARD['parts'], ref: {**BOARD['parts'][ref], 'type': 'nobody-knows-it'}}}
    device['types']['nobody-knows-it'] = device['types'][BOARD['parts'][ref]['type']]
    try:
        station.weigh(device, board)
    except ValueError:
        return
    raise AssertionError('a part that nobody weighed counted as nothing')


def nothing_is_lost():
    pile, _ = station.weigh(DEVICE, BOARD)
    whole = sum(row['grams'] for row in pile.rows)
    for key in ('place', 'stuff', 'what'):
        assert abs(sum(c['grams'] for c in pile.by(key).values()) - whole) < 1e-6 * whole
    assert all(row['mark'] in station.OFF and row['source'] for row in pile.rows)


def devices_add_up():
    one = station.report(DEVICE, *station.weigh(DEVICE, BOARD), MARKET)
    whole, twice = add.add([(3, one)]), add.add([(1, one), (2, one)])
    assert abs(whole['metals']['copper']['grams'] - 3 * one['metals']['copper']['grams']) < 1e-9
    assert all(abs(whole['metals'][m][k] - twice['metals'][m][k]) < 1e-9 for m in whole['metals'] for k in ('grams', 'least', 'most')) and whole['devices'] == twice['devices']


def a_list_is_read_as_it_is_written():
    lists = station.critical(MARKET)
    assert 'canada' in lists['copper'] and 'gold' not in lists and lists['silver'] == ['usa'], lists


def prices_have_a_day_and_a_place():
    for metal, entry in MARKET['prices'].items():
        assert entry['date'] and entry['url'].startswith('https://') and entry['mark'] in station.OFF, metal


if __name__ == '__main__':
    checks = [value for name, value in list(globals().items()) if callable(value) and getattr(value, '__module__', '') == '__main__' and name not in ('small_board', 'plate')]
    bad = 0
    for check in checks:
        try:
            check()
            print(f'ok     {check.__name__.replace("_", " ")}')
        except Exception as error:
            bad += 1
            print(f'FAILED {check.__name__.replace("_", " ")}: {type(error).__name__} {str(error)[:300]}')
    sys.exit(bad > 0)
