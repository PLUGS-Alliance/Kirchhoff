"""Writes spoil/core/src/golden.rs: Python's own answers (tests/stations.py) on small inputs made here from the real
ones. Run it from the top of the repository, with the Python and numpy that the twin's tests use:

    python3 spoil/make_goldens.py

It reads tests/spoiled.json, the design (through tests/stations.py, which composes it into out/composed/) and the
released board, results/micro-inverter/board.jsonl. It starts no twin: a stand-in takes the twin's place."""
import contextlib, copy, hashlib, io, json, os, pathlib, sys, tempfile
sys.argv = ['stations.py']
sys.path.insert(0, 'tests')
import stations
import numpy

ORIGINAL_TWIN = stations.twin
sha = lambda b: hashlib.sha256(b).hexdigest()
SPOILED = stations.SPOILED
out = {}

# The device: the parts, the stage and the types that an edit names, each whole, in the design's order.
design = json.loads(stations.DEVICE.read_text())
want = {}
for g in ('schematic', 'devices'):
    for case in SPOILED[g]['cases']:
        for how in case['edits']:
            path = next(how[k] for k in ('set', 'set_where', 'reverse') if k in how)
            want.setdefault(path[0], set())
            if len(path) > 1:
                want[path[0]].add(path[1])
mini = {}
for top, value in design.items():
    if top not in want:
        continue
    if want[top] and isinstance(value, dict):
        mini[top] = {k: v for k, v in value.items() if k in want[top]}
    else:
        mini[top] = value
mini['about'] = 'a small device made from the design for the test: what the edits name'
device_text = json.dumps(mini)
shas = []
for g in ('schematic', 'devices'):
    for case in SPOILED[g]['cases']:
        d = json.loads(device_text)
        for how in case['edits']:
            stations.edit_device(d, how)
        shas.append(sha(json.dumps(d).encode()))
out['DEVICE'] = device_text
out['DEVICE_SHAS'] = shas

# The board: the lines the cases pick on the real board, the lines beside them, and the first two.
real = pathlib.Path('results/micro-inverter/board.jsonl').read_text().splitlines()
picked = set()
class Pick(Exception): pass
group = SPOILED['board']
edits = [json.loads(l) for l in real]
seen = []
def recorder(device, station, folder):
    return False, ''
# Python's own picks, found by running its board on the real one with a twin that records nothing.
src = open('tests/stations.py').read()
board_src = src[src.index('def board(out):'):src.index('def raw(path):')]
# The picks: wrap pick to see which lines it gives.
ns = dict(stations.__dict__)
ns['twin'] = recorder
ns['tally'] = lambda name, results: 0
code = board_src.replace('    def figure(value):', '    pick = recorded(pick)\n\n    def figure(value):')
def recorded(pick):
    def inner(which):
        k = pick(which)
        seen.append(k)
        return k
    return inner
ns['recorded'] = recorded
exec(code, ns)
with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(t)
    (t / 'board.jsonl').write_text('\n'.join(real) + '\n')
    ns['board'](t)
for k in seen:
    for j in (k - 1, k, k + 1):
        if 0 <= j < len(real):
            picked.add(j)
picked |= {0, 1}
small = [real[k] for k in sorted(picked)]
out['BOARD'] = ''.join(l + '\n' for l in small)
board_shas = []
def board_twin(device, station, folder):
    board_shas.append(sha((folder / group['file']).read_bytes()))
    return False, ''
stations.twin = board_twin
with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(t)
    (t / 'board.jsonl').write_text(out['BOARD'])
    with contextlib.redirect_stdout(io.StringIO()):
        stations.board(t)
out['BOARD_SHAS'] = board_shas

# The circuit: two small answers of ngspice, whose numbers are exact in binary.
def header(names, rows):
    lines = ['Title: a small answer for the test', 'Date: Mon Dec 21 00:00:00  2026', 'Plotname: Transient Analysis',
             'Flags: real', f'No. Variables: {len(names)}', f'No. Points: {rows}   ', 'Variables:']
    lines += [f'\t{k}\t{n}\t{"time" if k == 0 else "current" if "i(" in n or "#" in n else "voltage"}' for k, n in enumerate(names)]
    return '\n'.join(lines) + '\nBinary:\n'
HARD = ['time', 'v(link)', 'v(sw1)', 'i(@q1[id])', 'l1#branch', 'i(@rf9[i])', 'v(n1)']
ISLAND = ['time', 'v(l)', 'i(@rf1[i])', 'v1#branch']
def table(names, rows, step):
    t = numpy.zeros((rows, len(names)))
    for i in range(rows):
        t[i, 0] = i / step
        for j in range(1, len(names)):
            t[i, j] = ((i * 7 + j * 13) % 101 - 50) / 8.0 * j
    return t
# A deck with the line that says when the switch opened, as the island's deck has it.
deck = '* the island that lived longest\nRopen a b 1\nVopen open 0 PWL(0 1 0.1000699208417608 1 0.10007002084176081 0)\n.end\n'
out['HARD_HEADER'] = header(HARD, 300)
out['ISLAND_HEADER'] = header(ISLAND, 200)
out['DECK'] = deck
circuit_shas, titles = [], []
def circuit_twin(device, station, folder):
    circuit_shas.append([sha((folder / 'hard.raw').read_bytes()), sha((folder / 'island.raw').read_bytes())])
    return False, ''
stations.twin = circuit_twin
with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(t)
    (t / 'circuit').mkdir()
    (t / 'circuit/hard.raw').write_bytes(out['HARD_HEADER'].encode() + table(HARD, 300, 1000).astype('<f8').tobytes())
    (t / 'circuit/island.raw').write_bytes(out['ISLAND_HEADER'].encode() + table(ISLAND, 200, 500).astype('<f8').tobytes())
    (t / 'circuit/island.cir').write_text(deck)
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        stations.circuit(t)
    out['PRISTINE'] = [sha((t / 'circuit/hard.raw').read_bytes()), sha((t / 'circuit/island.raw').read_bytes())]
for case, line in zip(SPOILED['circuit']['cases'], said.getvalue().splitlines()):
    titles.append(line[len('  WRONG '):line.rindex(': passed')])
noisy = ['noise_times' in c['change'] or 'noise_plus' in c['change'] for c in SPOILED['circuit']['cases']]
out['CIRCUIT_SHAS'] = [['', ''] if n else s for s, n in zip(circuit_shas, noisy)]
out['CIRCUIT_TITLES'] = titles

# What `twin` makes of what a station said, through a stand-in that says it.
stations.twin = ORIGINAL_TWIN
SAY = tempfile.mkdtemp()
pathlib.Path(SAY, 'say').write_text('#!/bin/sh\ncat "$SAY_OUT"; cat "$SAY_ERR" >&2; exit $SAY_CODE\n')
os.chmod(pathlib.Path(SAY, 'say'), 0o755)
stations.TWIN = str(pathlib.Path(SAY, 'say'))
stations.FIRMWARE = []
said = [(0, 'checking x\nPASS  x\n', ''), (1, 'a\nFAIL: thing ' + 'x' * 200 + '\n', '  FAIL  second\n'), (2, '', ''),
        (1, '  only words  \nline two\n', ''), (1, 'é' * 10 + '\n   FAIL ' + 'ü' * 300 + '\n', ''),
        (2, 'one\r\ntwo FAIL\r\n', 'three\n'), (1, '\n\n  \n', ' \t'), (3, 'a\nb\nc\nd\n', 'e'), (0, '', '  stderr only FAIL  ')]
judged = []
with tempfile.TemporaryDirectory() as t:
    for code, o, e in said:
        pathlib.Path(t, 'o').write_text(o)
        pathlib.Path(t, 'e').write_text(e)
        os.environ.update(SAY_OUT=str(pathlib.Path(t, 'o')), SAY_ERR=str(pathlib.Path(t, 'e')), SAY_CODE=str(code))
        try:
            refused, why = stations.twin('d', 's', 'f')
            judged.append([code, o, e, True, refused, why])
        except AssertionError:
            judged.append([code, o, e, False, False, ''])
out['JUDGED'] = judged

# The tally's lines.
groups = [('schematic', [('a', True, True, 'FAIL x'), ('b', True, False, 'ok'), ('c', False, True, 'FAIL y'), ('d', False, False, '')]),
          ('board', [('one', True, True, 'w'), ('two', False, False, 'w')]),
          ('circuit', [('x', True, False, ''), ('y', True, False, ''), ('z', False, True, 'FAIL z')]),
          ('devices', [('p', True, True, 'a'), ('q', True, True, 'b'), ('r', True, False, ''), ('s', False, False, ''),
                       ('t', False, False, ''), ('u', False, True, 'c')])]
tallies = []
for name, results in groups:
    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        missed = stations.tally(name, results)
    tallies.append([name, [list(r) for r in results], printed.getvalue(), missed])
out['TALLIES'] = tallies

def rs(text):
    assert '"###' not in text
    return 'r###"' + text + '"###'
lines = ['//! Python\'s own answers, written by spoil/make_goldens.py with tests/stations.py (Python 3.11.3, numpy 2.4.1), on',
         '//! small inputs made from the real ones: the device\'s parts and types that the edits name, the lines of the',
         '//! board that the cases pick and those beside them, two small answers of ngspice whose numbers are exact in binary,',
         '//! and what a stand-in twin said. Each `*_SHAS` is the SHA-256 of a spoiled file; "" for a case with noise, whose',
         '//! draws are not numpy\'s here.', '']
for key, value in out.items():
    text = value if isinstance(value, str) else json.dumps(value)
    assert len(text) < 30000, (key, len(text))
    lines.append(f'pub const {key}: &str = {rs(text)};')
    lines.append('')
lines.append(f'pub const SPOILED: &str = {rs(pathlib.Path("tests/spoiled.json").read_text())};')
pathlib.Path('spoil/core/src/golden.rs').write_text('\n'.join(lines) + '\n')
print({k: len(v if isinstance(v, str) else json.dumps(v)) for k, v in out.items()})
