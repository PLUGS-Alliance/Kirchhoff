"""A small OUT folder for the spoil cases: the real board's edits, a worst island, and ngspice answers with the real
files' headers and a few thousand made-up rows.

    python3 make_fixture.py WORK REAL_OUT BOARD

REAL_OUT is the OUT folder of a run of the twin (its worst-island.json and circuit/), BOARD the released board.jsonl.
It writes WORK/fixture/OUT, and a copy of the answers as they were in WORK/fixture/pristine for the stand-in twin."""
import json, math, pathlib, shutil, struct, sys
S = pathlib.Path(sys.argv[1]); REAL = pathlib.Path(sys.argv[2]); BOARD = pathlib.Path(sys.argv[3])
out = S / 'fixture/OUT'
for folder in (out / 'circuit', out / 'firmware', S / 'fixture/pristine'):
    folder.mkdir(parents=True, exist_ok=True)
shutil.copyfile(BOARD, out / 'board.jsonl')
shutil.copyfile(REAL / 'worst-island.json', out / 'worst-island.json')
for name, rows, stop in (('hard', 3000, 0.02), ('island', 2000, 0.3)):
    header = []
    with open(REAL / 'circuit' / f'{name}.raw', 'rb') as fh:
        for line in fh:
            header.append(line)
            if line.startswith(b'Binary:'):
                break
    names = []
    listing = False
    text = []
    for line in header:
        t = line.decode()
        if t.startswith('No. Points:'):
            line = f'No. Points: {rows}\n'.encode()
        if t.startswith('Variables:'):
            listing = True
        elif listing and t.split() and not t.startswith('Binary:'):
            names.append(t.split()[1])
        text.append(line)
    data = bytearray()
    for r in range(rows):
        t = stop * r / (rows - 1)
        row = [t] + [(1 + (k * 37 % 11)) * math.sin(2 * math.pi * 50 * t + k) + (0 if k % 5 else 0.25) for k in range(1, len(names))]
        data += struct.pack(f'<{len(names)}d', *row)
    (out / 'circuit' / f'{name}.raw').write_bytes(b''.join(text) + bytes(data))
    shutil.copyfile(out / 'circuit' / f'{name}.raw', S / 'fixture/pristine' / f'{name}.raw')
vopen = next(line for line in (REAL / 'circuit/island.cir').read_text().splitlines() if line.startswith('Vopen'))
(out / 'circuit/island.cir').write_text(f'* the island that lived longest\nRopen a b 1\n{vopen}\n.end\n')
print('made', out)
