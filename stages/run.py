#!/usr/bin/env python3
"""Runs the Bench's ten stages in order, for one device, and writes what each found.

    python3 stages/run.py [--quick] [--only N ...] [--seed 7] [--out results/stages]

Each stage writes `results/stages/NN-name/`: one JSON-lines file for each part, `predictions.json` with its hash, and
`summary.json`. This writes `results/stages/stages.json`, the ten summaries in one file, for the viewer. The exit code is
0 when no stage fails. A stage that can't run yet says so, and why, and that is not a failure.
"""
import argparse, importlib, json, pathlib, sys, time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import common  # noqa: E402


def stages():
    found = []
    for path in sorted(HERE.glob('s[0-9][0-9]_*.py')):
        module = importlib.import_module(path.stem)
        found.append(module)
    return found


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('--quick', action='store_true')
    ask.add_argument('--only', type=int, nargs='*')
    ask.add_argument('--seed', type=int, default=7)
    ask.add_argument('--out', default=str(common.OUT))
    args = ask.parse_args()
    common.self_test()
    ctx = common.Context(quick=args.quick, seed=args.seed, out=args.out)
    rows, failed = [], []
    for module in stages():
        stage = module.STAGE
        if args.only and stage['n'] not in args.only:
            continue
        began = time.time()
        try:
            row = module.run(ctx)
        except SystemExit as why:
            row = common.summary(ctx, stage, 'could not run', None, [], why=str(why))
        row['seconds'] = round(time.time() - began, 1)
        rows.append(row)
        if row['verdict'] == 'fail':
            failed.append(stage['n'])
        score = '' if row.get('score') is None else f"{row['score']:.3f}"
        print(f"{stage['n']:2d}  {stage['title']:38} {row['verdict']:12} {score:>6}  {row['seconds']:6.1f} s", flush=True)
    pathlib.Path(args.out).mkdir(parents=True, exist_ok=True)
    whole = pathlib.Path(args.out) / 'stages.json'
    if not args.only:
        whole.write_text(json.dumps({'stamp': ctx.stamp, 'specification': ctx.stamp['specification'], 'stages': rows}, indent=1))
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
