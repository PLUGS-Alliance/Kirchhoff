"""Adds up what many devices are made of: a home, a feeder or a country.

    python3 materials/add.py COUNT=materials.json [COUNT=other.json ...] [--out FILE]

Each file is what `check.py` wrote for one device. The sum keeps each figure's least and most, and which lists a metal is on,
so that a home with three kinds of device adds up like one device. The marks stay too: a sum of guesses is a guess.
"""
import argparse, json, pathlib


def add(pairs):
    whole = {'devices': {}, 'mass': 0.0, 'metals': {}, 'watts': 0.0, 'paid_cad': 0.0}
    for count, one in pairs:
        if count < 0:
            raise SystemExit(f'{count:g} devices cannot be')
        whole['devices'][one['device']] = whole['devices'].get(one['device'], 0) + count
        whole['mass'] += count * one['mass']
        whole['watts'] += count * one['per']['watts']
        whole['paid_cad'] += count * one['worth']['paid_cad']
        for metal, cell in one['metals'].items():
            into = whole['metals'].setdefault(metal, {'grams': 0.0, 'least': 0.0, 'most': 0.0, 'marks': {}, 'lists': cell['lists']})
            for key in ('grams', 'least', 'most'):
                into[key] += count * cell[key]
            for mark, grams in cell['marks'].items():
                into['marks'][mark] = into['marks'].get(mark, 0.0) + count * grams
    whole['metals'] = dict(sorted(whole['metals'].items(), key=lambda item: -item[1]['grams']))
    return whole


def main():
    ask = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    ask.add_argument('what', nargs='+', help='such as 1000=results/micro-inverter/materials.json')
    ask.add_argument('--out', type=pathlib.Path)
    said = ask.parse_args()
    whole = add([(float(count), json.loads(pathlib.Path(path).read_text())) for count, path in (word.split('=', 1) for word in said.what)])
    if said.out:
        said.out.write_text(json.dumps(whole, indent=1) + '\n')
    print(', '.join(f'{count:,.0f} x {name}' for name, count in whole['devices'].items()) + f': {whole["mass"] / 1000:,.1f} kg, and {whole["paid_cad"]:,.2f} CAD as scrap')
    for metal, cell in whole['metals'].items():
        print(f'  {metal:11} {cell["grams"] / 1000:14,.3f} kg ({cell["least"] / 1000:,.3f} to {cell["most"] / 1000:,.3f})  {" ".join(cell["lists"]) or "on no list"}')


if __name__ == '__main__':
    main()
