"""Compares a Python run and a Rattle run of the spoil cases (run.sh): what each printed and how each ended, and the
stand-ins' logs, call by call: the words each was given, the SHA-256 of each spoiled file it read, and each deck;
and what each left behind.

    python3 compare.py WORK A B GROUP...

The run folders' names are made alike, and a path that starts with two slashes is read as one that starts with one,
as Linux reads it. In circuit, the cases with noise are expected to differ: their draws are not numpy's. It ends with 1
if anything else differs."""
import json, pathlib, sys
work, a, b, groups = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:]
spoiled = json.loads((pathlib.Path(__file__).resolve().parents[2] / 'tests/spoiled.json').read_text())


def calls(side, group):
    def alike(value):
        if isinstance(value, str):
            value = value.replace(f'/{side}/', '/RUN/')
            return value[1:] if value.startswith('//') and not value.startswith('///') else value
        if isinstance(value, list):
            return [alike(v) for v in value]
        if isinstance(value, dict):
            return {k: alike(v) for k, v in value.items()}
        return value
    return [alike(json.loads(line)) for line in (work / side / f'{group}.log').read_text().splitlines()]


bad = 0
for group in groups:
    left, right = calls(a, group), calls(b, group)
    noisy = set()
    if group == 'circuit':
        noisy = {k for k, case in enumerate(spoiled['circuit']['cases']) if {'noise_times', 'noise_plus'} & set(case['change'])}
    differ = [k for k, (x, y) in enumerate(zip(left, right)) if x != y]
    printed = (work / a / f'{group}.out').read_text() == (work / b / f'{group}.out').read_text()
    errors = (work / b / f'{group}.err').read_text()
    # What each left behind: the answers of ngspice as they were, and no spoiled folder.
    left_behind = []
    for side in (a, b):
        out = work / side / group / 'OUT'
        if (out / spoiled['spoiled']).exists():
            left_behind.append(f'{side} left {spoiled["spoiled"]}/')
        for raw in sorted((work / 'fixture/pristine').glob('*.raw')):
            if (out / spoiled['circuit']['folder'] / raw.name).read_bytes() != raw.read_bytes():
                left_behind.append(f'{side} left {raw.name} changed')
    fine = printed and len(left) == len(right) and set(differ) <= noisy and not errors.strip() and not left_behind
    bad += not fine
    print(f'{group}: printed and ended {"alike" if printed else "DIFFERENTLY"}; {len(left)} and {len(right)} calls; '
          f'calls that differ {differ} (noise cases {sorted(noisy)}); {"same" if fine else "NOT THE SAME"}')
    for one in left_behind:
        print(f'  {one}')
    if errors.strip():
        print(f'  {b} said on stderr: {errors[:500]}')
sys.exit(1 if bad else 0)
