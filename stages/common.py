"""What every stage of the Bench shares: the stamp, the log, a prediction with its range, and the scores.

A stage is a module `stages/sNN_name.py`. It has

    STAGE = {'n': 2, 'name': 'supply', 'title': 'Supply chain and logistics', 'physical': 'Rev 1: real orders and quotes'}
    def run(ctx): ...      # returns the stage's summary, a dict with at least 'verdict', 'score' and 'parts'

`stages/run.py` calls each one with a `Context`. A stage writes one JSON line for each thing that it predicts, measures,
judges or scores, into one file for each part of its work: `results/stages/NN-name/PART.jsonl`. Every line names the
Specification revision that it was graded against, and the stamp of everything else that it used.

Two words for what does the judging. A **test station** copies one rig of a laboratory, which the station names, with the
standard's test that the rig runs. A **design check** reads files alone: a schematic, a layout, a bill of materials, a
declaration. Nothing physical stands behind it.

The grades are for learning. No grade here is a target, a reward or a ranking for anybody, for the first three passes of
the loop at least (meta specification, 20 December 2026). They are read at the loop review, to choose what to fix next.
"""
import datetime, hashlib, json, math, pathlib, subprocess

import draw

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / 'results' / 'stages'
DEVICE = ROOT / 'devices' / 'micro-inverter.json'


def sha(data, n=64):
    if isinstance(data, str):
        data = data.encode()
    return hashlib.sha256(data).hexdigest()[:n]


def _git(*words):
    done = subprocess.run(['git', '-C', str(ROOT), *words], capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else None


def specification():
    """The revision of the Specification that this run is graded against, in one line and in full."""
    spec = json.loads((ROOT / 'requirements' / 'specification.json').read_text())
    line = f"{spec['name']}, {spec['class']} {spec['rev']}, {spec['repository']}@{spec['commit']}"
    return line, spec


def stamp():
    """One stamp naming the five things a score rests on: the Specification, the test list, the Bench, the pool and the
    weights (meta specification, fix 2). A score without all five is not a score."""
    line, spec = specification()
    pool = sorted(p for folder in ('bench/faults', 'results/faults', 'stages/pool') for p in (ROOT / folder).glob('**/*.json'))
    weights = ROOT / 'bench' / 'weights.json'
    # The Bench is named by what its graders say, not by a commit, so a score worked out again from the same code has the same stamp.
    grader = sorted(p for pattern in GRADER for p in ROOT.glob(pattern))
    whole = {
        'specification': line,
        'specification_files': spec['files'],
        # Our reading of it as figures, which every grader takes its limits from (bench/spec.py).
        'limits': f"requirements/limits/{spec['class']}.json@" + sha((ROOT / 'requirements' / 'limits' / f"{spec['class']}.json").read_bytes(), 12),
        'tests': 'requirements/micro-inverter.json@' + sha((ROOT / 'requirements' / 'micro-inverter.json').read_bytes(), 12),
        'bench': f'{len(grader)} files of graders@' + sha(b''.join(p.read_bytes() for p in grader), 12),
        'pool': f'{len(pool)} files@' + sha(b''.join(p.read_bytes() for p in pool), 12),
        'weights': ('bench/weights.json@' + sha(weights.read_bytes(), 12)) if weights.exists() else 'bench/score.py@' + sha((ROOT / 'bench' / 'score.py').read_bytes(), 12),
    }
    whole['id'] = sha(json.dumps(whole, sort_keys=True), 12)
    return whole


def world(wid):
    """The facts of one of stages 1 to 5: worlds/<id>.json (the sellers, the line, the facility, the bench). Stages 6 to
    10 read theirs from places/<id>.json."""
    return json.loads((ROOT / 'worlds' / f'{wid}.json').read_text())


def world_line(wid):
    """The world file by path and hash, for a stage's summary."""
    return f'worlds/{wid}.json@' + sha((ROOT / 'worlds' / f'{wid}.json').read_bytes(), 12)


STAMP_KEYS = ('specification', 'tests', 'bench', 'pool', 'weights', 'id')
GRADER = ('bench/*.py', 'bench/kinds.json', 'bench/functions.json', 'bench/board.json', 'bench/family.json', 'stages/*.py', 'places/*.json', 'worlds/*.json',
          'twin/src/*.rs', 'control/src/*.rt', 'control/specs/*.antt', 'firmware/src/*.rs', 'board/src/*.rt', 'circuit/src/*.rt',
          'draw/src/*', 'draw/specs/*.antt', 'place/src/*', 'place/main/*', 'lifecycle/src/*')


def stamped(row):
    """Whether a score row carries a full stamp. `stages/check.py` holds every score to this."""
    st = row.get('stamp') or {}
    return all(st.get(k) for k in STAMP_KEYS)


class Context:
    def __init__(self, quick=False, seed=7, device=DEVICE, out=OUT):
        self.quick, self.seed, self.out = quick, seed, pathlib.Path(out)
        self.device_path = pathlib.Path(device)
        self.device = json.loads(self.device_path.read_text())
        self.stamp = stamp()
        self.root = ROOT

    def folder(self, stage):
        folder = self.out / f"{stage['n']:02d}-{stage['name']}"
        folder.mkdir(parents=True, exist_ok=True)
        return folder

    def log(self, stage, part):
        return Log(self, stage, part)

    def rng(self, salt=''):
        """The Draw port: one stream of random numbers for one part of a stage, from the run's seed and a salt."""
        return draw.Draw(self.seed, salt)


class Log:
    """One file of JSON lines for one part of a stage. It starts empty on each run."""

    def __init__(self, ctx, stage, part):
        self.ctx, self.stage, self.part = ctx, stage, part
        self.path = ctx.folder(stage) / f'{part}.jsonl'
        self.path.write_text('')
        self.rows = []

    def write(self, kind, what, **fields):
        row = {'at': datetime.datetime.now().astimezone().isoformat(timespec='seconds'), 'stage': self.stage['n'],
               'part': self.part, 'kind': kind, 'what': what, **fields,
               'specification': self.ctx.stamp['specification'], 'stamp': self.ctx.stamp}
        if kind == 'score' and not stamped(row):
            raise SystemExit(f'a score without a full stamp: {what}')
        with self.path.open('a') as f:
            f.write(json.dumps(row) + '\n')
        self.rows.append(row)
        return row

    def predict(self, what, samples, unit, mark='E', source='', case=None):
        return self.write('predict', what, case=case, unit=unit, mark=mark, source=source, **spread(samples))

    def measure(self, what, value, unit, limit=None, better=None, passed=None, mark='E', source='', case=None, station=None, check=None):
        return self.write('measure', what, case=case, value=value, unit=unit, limit=limit, better=better, passed=passed,
                          mark=mark, source=source, station=station, check=check)

    def verdict(self, what, passed, why='', case=None, station=None, check=None):
        return self.write('verdict', what, case=case, passed=passed, why=why, station=station, check=check)

    def score(self, what, value, how, case=None, **fields):
        return self.write('score', what, case=case, value=value, how=how, **fields)

    def note(self, what, text):
        return self.write('note', what, text=text)


def quantile(s, q):
    """The q-quantile of sorted draws, by linear interpolation: x = q (n - 1), then s[lo] + (s[hi] - s[lo]) (x - lo)."""
    x = q * (len(s) - 1)
    lo = math.floor(x)
    hi = min(lo + 1, len(s) - 1)
    return s[lo] + (s[hi] - s[lo]) * (x - lo)


def spread(samples):
    """The 5th, 50th and 95th percentiles of a list of draws."""
    s = sorted(samples)
    if not s:
        raise SystemExit('a prediction with no draws')
    return {'p5': quantile(s, 0.05), 'p50': quantile(s, 0.5), 'p95': quantile(s, 0.95), 'draws': len(s)}


def register(ctx, stage, predictions):
    """Store a stage's predictions, with their hash, before anything is measured. A later measurement is scored against
    this file, and the hash shows whether it was changed after the fact (twin method paper; synthesis, conflict 21)."""
    folder = ctx.folder(stage)
    text = json.dumps({'stage': stage['n'], 'stamp': ctx.stamp, 'predictions': predictions}, indent=1, sort_keys=True)
    (folder / 'predictions.json').write_text(text)
    digest = sha(text)
    (folder / 'predictions.sha256').write_text(digest + '  predictions.json\n')
    return digest


# The scores. Each one is 1 at best and 0 at worst, and none can be gamed by refusing or accepting everything.

def detection(misses, faulty, false_alarms, sound):
    """1, less the share of faulty cases passed, less the share of sound cases refused, and never under 0. A checker that
    refuses everything scores 0, and so does one that accepts everything."""
    if faulty == 0 or sound == 0:
        raise SystemExit('a detection score needs faulty cases and sound cases both')
    return max(0.0, 1 - misses / faulty - false_alarms / sound)


def tester(right, faulty, false_alarms, sound, craft):
    """A tester's score: catch x (0.7 + 0.3 craft). `right` counts the faulty units that it failed for a reason the fault
    really breaks. A unit failed for no reason, or for the wrong one, catches nothing. Sound units that it fails count
    against the catch, so a tester that fails every unit scores 0 (Ops question q-should-a-tester-that-fails, 19 Dec)."""
    catch = max(0.0, right / faulty - false_alarms / sound) if faulty and sound else 0.0
    return catch * (0.7 + 0.3 * max(0.0, min(1.0, craft))), catch


def en(predicted, u_predicted, measured, u_measured):
    """The normalised error between a prediction and a measurement, each with its expanded uncertainty (k = 2).
    |En| <= 1 is a pass."""
    return (predicted - measured) / math.hypot(u_predicted, u_measured)


def coverage(rows):
    """How often the 90 % ranges held, and how narrow they were: [(p5, p95, measured), ...]. With 30 values, fewer than
    24 inside rejects the twin's calibration (binomial, twin method paper)."""
    inside = sum(1 for lo, hi, x in rows if lo <= x <= hi)
    alpha = 0.10
    interval = sum((hi - lo) + (2 / alpha) * max(0, lo - x) + (2 / alpha) * max(0, x - hi) for lo, hi, x in rows) / len(rows)
    return {'inside': inside, 'of': len(rows), 'share': inside / len(rows), 'interval_score': interval}


def summary(ctx, stage, verdict, score, parts, **more):
    """The stage's summary file. `verdict` is pass, fail or not run. `score` is in 0 to 1, or None where nothing is graded."""
    row = {'stage': stage['n'], 'name': stage['name'], 'title': stage['title'], 'verdict': verdict, 'score': score,
           'parts': parts, 'physical': stage.get('physical', ''), 'rev': stage.get('rev', 'Rev 0, digital'),
           'specification': ctx.stamp['specification'], 'stamp': ctx.stamp, **more}
    (ctx.folder(stage) / 'summary.json').write_text(json.dumps(row, indent=1))
    return row


def self_test():
    assert detection(0, 10, 0, 10) == 1.0
    assert detection(0, 10, 10, 10) == 0.0      # refuses everything
    assert detection(10, 10, 0, 10) == 0.0      # accepts everything
    assert tester(0, 10, 10, 10, craft=1.0)[0] == 0.0      # fails every unit, tidy papers
    assert abs(tester(10, 10, 0, 10, craft=1.0)[0] - 1.0) < 1e-12
    assert abs(tester(10, 10, 0, 10, craft=0.0)[0] - 0.7) < 1e-12
    assert abs(en(10, 1, 10.5, 1) + 0.3536) < 1e-3
    c = coverage([(0, 1, 0.5), (0, 1, 2)])
    assert c['inside'] == 1 and c['share'] == 0.5
    s = spread(list(range(101)))
    assert s['p5'] == 5 and s['p50'] == 50 and s['p95'] == 95
    return True


if __name__ == '__main__':
    print('stages/common.py:', 'ok' if self_test() else 'failed')
    print(json.dumps(stamp(), indent=1))
