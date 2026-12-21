"""What the five stages in place share: inputs with a mark and a source, draws over them, and the sorting of a pool.

Stages 6 to 10 put the device where it lives, from the house to the country. Each stage predicts a quantity with its
5th, 50th and 95th percentiles from draws over its uncertain inputs. Every input is a row here, with a mark (K known
from a source that was read, E worked out from one or read second-hand, ? a guess) and its source. A stage's summary
counts its inputs by mark.

The inputs are facts, so they live in `places/<id>.json`, one file a place, which the Rattle crate `place/` reads too.
A range `lo .. mid .. hi` is read as the 10th, 50th and 90th percentiles, as PLUGS's Reckon models read their ranges
(plugs-models engine/docs/text.md: "p10 .. p50 .. p90"). It is drawn from two halves of a normal joined at `mid`, each
half as wide as its side needs, and cut at the input's bounds. A range that spans a factor of ten or more is drawn so in
its logarithm. The shape is this file's choice: Reckon's own shape may differ in the tails.

This file has no stage of its own: `stages/run.py` runs only files named `sNN_*.py`.
"""
import hashlib, json, math, os, pathlib, subprocess, sys
from collections import Counter

import numpy as np

import common

MARKS = ('K', 'E', '?')
POOL = common.ROOT / 'stages' / 'pool'
PLACES = common.ROOT / 'places'


def place_file(pid):
    """A place's file: its stage, its inputs and its tables (places/<id>.json)."""
    return json.loads((PLACES / f'{pid}.json').read_text())


def plugs_models_repository():
    """Where PLUGS's models repository is: $PLUGS_MODELS_REPOSITORY, or a folder named plugs-models beside this one, as
    bench/spec.py's plugs_repository() finds PLUGS's own."""
    named = os.environ.get('PLUGS_MODELS_REPOSITORY')
    for folder in ([pathlib.Path(named)] if named else []) + [common.ROOT.parent / 'plugs-models', common.ROOT.parent.parent / 'plugs-models']:
        if (folder / '.git').exists():
            return folder
    return None


def pinned(pin):
    """A file of another of PLUGS's repositories, as it was at the pinned commit, read with `git show COMMIT:PATH` and
    refused if its sha256 differs from the pin's. The words of each refusal name no folder on this machine, so the
    Rattle port (place/main) writes the same ones."""
    named = f"{pin['path']} of {pin['repository']}@{pin['commit']}"
    repository = plugs_models_repository()
    if repository is None:
        raise SystemExit(f"{named} is needed, and PLUGS's models repository is not here. Set PLUGS_MODELS_REPOSITORY.")
    done = subprocess.run(['git', '-C', str(repository), 'show', f"{pin['commit']}:{pin['path']}"], capture_output=True)
    if done.returncode != 0:
        raise SystemExit(f"{named} can't be read: git show failed")
    got = hashlib.sha256(done.stdout).hexdigest()
    if got != pin['sha256']:
        raise SystemExit(f"{named} has sha256 {got[:12]}, and the pin says {pin['sha256'][:12]}")
    return done.stdout


def stage_of(pid):
    return dict(place_file(pid)['stage'])


def file_line(pid):
    """The place file by path and hash, for a stage's summary: a score names each file it rests on."""
    path = PLACES / f'{pid}.json'
    return f'places/{pid}.json@' + common.sha(path.read_bytes(), common.STAMPS['digits'])


def device_figure(device, paths):
    """The product of the first words of the named fields of a device file, such as 'rating.power'."""
    value = 1.0
    for i, path in enumerate(paths):
        field = device
        for key in path.split('.'):
            field = field[key]
        number = float(field[0].split()[0])
        value = number if i == 0 else value * number
    return value


def rule_figure(key):
    """The first word of one of the Specification's rules under its default profile, such as 300 for '300 s'. The rules
    are the Specification's, not the device's: a device file says what the device is, and its limits come from
    requirements/limits/ (bench/spec.py)."""
    sys.path.insert(0, str(common.ROOT / 'bench'))
    import spec
    try:
        rules = spec.default().rules()
    except spec.Refused as why:
        raise SystemExit(str(why))
    if key not in rules:
        raise SystemExit(f'the Specification has no rule {key}')
    return float(rules[key][0].split()[0])


class Inputs:
    """Every input figure of one stage."""

    def __init__(self):
        self.rows = {}

    @classmethod
    def load(cls, pid, device, fill=None):
        """A place's inputs, in its file's order. `fill` gives the words of a source that names its fields, as
        {'materials': {'mass': '...', ...}}."""
        I = cls()
        for row in place_file(pid)['inputs']:
            source = row['source']
            if 'fill' in row:
                for key, words in fill[row['fill']].items():
                    source = source.replace('{' + key + '}', words)
            if 'lo' in row:
                I.range(row['name'], row['lo'], row['mid'], row['hi'], row['unit'], row['mark'], source,
                        low=row.get('low', 0.0), high=row.get('high'), log=row.get('log'))
                continue
            if 'device' in row or 'rule' in row:
                value = rule_figure(row['rule']) if 'rule' in row else device_figure(device, row['device'])
                if 'divide' in row:
                    value = value / row['divide']
                if 'round' in row:
                    value = round(value, row['round'])
            else:
                value = row['value']
            I.fixed(row['name'], value, row['unit'], row['mark'], source)
        return I

    def range(self, name, lo, mid, hi, unit, mark, source, low=0.0, high=None, log=None):
        """`lo`, `mid` and `hi` are the 10th, 50th and 90th percentiles. Draws are cut at `low` and `high`."""
        if mark not in MARKS:
            raise SystemExit(f'input {name}: the mark {mark!r} is not K, E or ?')
        if not lo <= mid <= hi:
            raise SystemExit(f'input {name}: {lo} .. {mid} .. {hi} is not in order')
        if log is None:
            log = lo > 0 and hi / lo >= 10
        self.rows[name] = {'lo': lo, 'mid': mid, 'hi': hi, 'unit': unit, 'mark': mark, 'source': source,
                           'low': low, 'high': high, 'drawn': 'split normal in the logarithm' if log else 'split normal'}

    def fixed(self, name, value, unit, mark, source):
        if mark not in MARKS:
            raise SystemExit(f'input {name}: the mark {mark!r} is not K, E or ?')
        self.rows[name] = {'value': value, 'unit': unit, 'mark': mark, 'source': source}

    def __getitem__(self, name):
        row = self.rows[name]
        return row['value'] if 'value' in row else row['mid']

    def lo(self, name):
        row = self.rows[name]
        return row.get('lo', row.get('value'))

    def hi(self, name):
        row = self.rows[name]
        return row.get('hi', row.get('value'))

    def draw(self, name, rng, n):
        row = self.rows[name]
        if 'value' in row:
            return np.full(n, float(row['value']))
        if row['lo'] == row['hi']:
            return np.full(n, float(row['mid']))
        return split(rng, row['lo'], row['mid'], row['hi'], n, row['low'], row['high'],
                     log=row['drawn'].endswith('logarithm'))

    def mark(self, name):
        return self.rows[name]['mark']

    def source(self, name):
        return self.rows[name]['source']

    def marks(self):
        counted = Counter(row['mark'] for row in self.rows.values())
        return {m: counted.get(m, 0) for m in MARKS}

    def log(self, log):
        for name, row in self.rows.items():
            log.write('input', name, **row)

    def line(self):
        m = self.marks()
        return f"{sum(m.values())} inputs: {m['K']} K, {m['E']} E, {m['?']} ?"


Z90 = 1.2815515655446004   # the 90th percentile of a standard normal


def split(rng, lo, mid, hi, n, low=0.0, high=None, log=False):
    """Draws whose 10th, 50th and 90th percentiles are lo, mid and hi: two half normals joined at mid, cut at the bounds."""
    if log:
        x = split(rng, math.log(lo), math.log(mid), math.log(hi), n, low=None, high=None)
        x = np.exp(x)
    else:
        z = rng.standard_normal(n)
        x = mid + np.where(z < 0, (mid - lo), (hi - mid)) * z / Z90
    if low is not None:
        x = np.maximum(x, low)
    if high is not None:
        x = np.minimum(x, high)
    return x


def stream(ctx, salt):
    """The Draw port (stages/draw.py): one stream from the run's seed and a salt, so each part draws the same numbers each
    run, and the Rattle crate draws the same ones."""
    return ctx.rng(salt)


def draws(ctx, full=2000, quick=300):
    return quick if ctx.quick else full


def p(samples, q):
    """The q-th percentile, by linear interpolation between the sorted draws: common.spread's rule, which the Rattle
    port follows step for step (R. Hyndman and Y. Fan, "Sample quantiles in statistical packages", 1996, their type 7)."""
    s = sorted(float(x) for x in np.asarray(samples, dtype=float).ravel())
    return common.quantile(s, q / 100)


def triple(samples):
    s = sorted(float(x) for x in np.asarray(samples, dtype=float).ravel())
    return {'p5': common.quantile(s, 0.05), 'p50': common.quantile(s, 0.5), 'p95': common.quantile(s, 0.95)}


def predict(log, preds, what, samples, unit, mark, source, case=None, **more):
    """Write one prediction and keep it for the register. `samples` is an array of draws."""
    s = [float(x) for x in np.asarray(samples, dtype=float).ravel()]
    row = log.predict(what, s, unit, mark=mark, source=source, case=case)
    preds.append({'what': what, 'case': case, 'unit': unit, 'mark': mark, 'source': source,
                  'p5': row['p5'], 'p50': row['p50'], 'p95': row['p95'], 'draws': row['draws'], **more})
    return row


def judge(log, what, value, limit, unit, better, source, mark, check, case=None, station=None, **more):
    """A twin figure against a limit from whoever is harmed. It is written as a verdict and never as measured."""
    passed = value <= limit if better == 'lower' else value >= limit
    return log.write('verdict', what, case=case, passed=bool(passed), value=value, limit=limit, unit=unit,
                     better=better, limit_source=source, limit_mark=mark, check=check, station=station, **more)


def load_pool(stage):
    path = POOL / f"{stage['n']:02d}-{stage['name']}.json"
    if not path.exists():
        raise SystemExit(f'no pool at {path}')
    pool = json.loads(path.read_text())
    cases = pool['cases']
    if not any(c['faulty'] for c in cases) or all(c['faulty'] for c in cases):
        raise SystemExit(f'{path.name}: a pool needs faulty cases and sound cases both')
    return pool, path


def sort_pool(log, results, about):
    """Score how well a stage's checks sort its pool. `results` holds one dict a case: case, faulty, refused, why."""
    faulty = [r for r in results if r['faulty']]
    sound = [r for r in results if not r['faulty']]
    misses = [r['case'] for r in faulty if not r['refused']]
    alarms = [r['case'] for r in sound if r['refused']]
    for r in results:
        right = r['refused'] == r['faulty']
        log.write('verdict', f"pool case {r['case']}", case=r['case'], passed=right, faulty=r['faulty'],
                  refused=r['refused'], why=r['why'], check=r.get('check', ''),
                  **{k: r[k] for k in ('shares', 'detail') if k in r})
    value = common.detection(len(misses), len(faulty), len(alarms), len(sound))
    log.score('pool', value, how='1, less the share of faulty cases passed, less the share of sound cases refused',
              misses=misses, faulty=len(faulty), false_alarms=alarms, sound=len(sound), about=about)
    return {'score': value, 'faulty': len(faulty), 'missed': misses, 'sound': len(sound), 'refused_sound': alarms}


def interp(x, xp, fp):
    """Linear interpolation in a table, as numpy's interp: the end values outside it, and fp[j] at xp[j] exactly."""
    x = np.asarray(x, dtype=float)
    return np.interp(x, np.asarray(xp, dtype=float), np.asarray(fp, dtype=float))
