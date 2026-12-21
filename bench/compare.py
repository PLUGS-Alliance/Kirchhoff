"""Does this folder's netlist agree with the circuit check's? Both get the same orders, those of the control code in the
trip station, and the two sets of figures are laid side by side.

    python3 bench/compare.py DEVICE.json FOLDER-OF-THE-CIRCUIT-STATION OUT
"""
import json, pathlib, re, sys
from deck import Circuit, Run, write
from judge import losses, steady, stands
from solve import Answer, solve

# What it compares, and how it runs the deck: bench/compare.json.
SET = json.loads((pathlib.Path(__file__).resolve().parent / 'compare.json').read_text())


def blocks(text):
    """The deck's statements, with their continued lines."""
    return re.split(r'\n(?!\+)', text)


def main():
    device, station, out = (pathlib.Path(a) for a in sys.argv[1:4])
    circuit = Circuit(json.loads(device.read_text()))
    theirs = blocks((station / SET['steady']).read_text())
    gates = {re.match(r'V(\w+)g ', b)[1]: b for b in theirs if re.match(r'VQ\w+g ', b)}
    mains = next(b for b in theirs if b.startswith('Bmains'))
    angle = float(re.search(r'sin\([\d.e-]+\*time\+([\d.e-]+)\)', mains)[1]) / 6.283185307179586
    stop, record = SET['stop'], SET['record']
    run = Run(angle=angle, stop=stop)
    deck = write(circuit, run, SET['title'])
    kept = []
    for line in deck.lines:
        if re.match(r'V(q\w+)g |Vway', line):
            continue
        switch = re.match(r'S(q\w+) (\S+) (\S+) way[pn] 0 switch', line)
        kept.append(f'S{switch[1]} {switch[2]} {switch[3]} {switch[1]}_g 0 switch' if switch else line)
    deck.lines = kept + list(gates.values())
    raw = out / f"{SET['deck']}.raw"
    answer = Answer(raw) if raw.exists() else solve({SET['deck']: deck.text(SET['step'], stop, record)}, out, SET['workers'])[SET['deck']]
    if isinstance(answer, str):
        raise SystemExit(answer)
    mine = steady(circuit, deck, answer, run)
    had = json.loads((station / SET['losses']).read_text())
    rows = {'sent': (had['sent'], mine['sent'])}
    lost = [k for k in had if k not in SET['not_lost']]
    rows['lost, all parts together'] = (sum(had[k] for k in lost), sum(mine['losses'].get(k, 0) for k in lost))
    for kind in SET['kinds']:
        rows[f'lost in {kind}'] = (sum(had[k] for k in lost if k[0] == kind), sum(mine['losses'].get(k, 0) for k in lost if k[0] == kind))
    seen = {f'{r[0]} {r[1]}': r[2] for r in stands(circuit, deck, answer, record)}
    (out / SET['out']).write_text(json.dumps({'figures': rows, 'stands': seen, 'seconds': getattr(answer, 'took', None)}, indent=1))
    for name, (a, b) in rows.items():
        print(f'{name:28} circuit check {a:9.3f}   here {b:9.3f}   {100 * (b / a - 1) if a else 0:+.1f} %')
    for name in SET['shown']:
        print(name, round(seen.get(name, 0), 1))


if __name__ == '__main__':
    main()
