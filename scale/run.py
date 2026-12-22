#!/usr/bin/env python3
"""Builds the feeder for each machine it runs on, checks that all of them give the same bits, and times them.

  python3 scale/run.py build OUT     the GPU and WebAssembly runners (Bazel builds the Rattle one: //scale/trial)
  python3 scale/run.py check OUT [PART]   every cut on every machine against one thread, and the controls that must
                                     differ. PART is `one`, `one-long` (longer lines) or `float`; all of them if left out
  python3 scale/run.py time OUT      the least wall and CPU seconds of each, in OUT/times.json

OUT is a folder for what this makes. `trial` is copied there from bazel-bin. Python starts programs and compares what
they print. It works out nothing of the feeder.
"""
import json, os, re, resource, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OUT = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else None


def sh(*args):
    subprocess.run(args, check=True)


def build():
    os.makedirs(OUT, exist_ok=True)
    shutil.copy(f"{ROOT}/bazel-bin/scale/trial/trial", f"{OUT}/trial")
    os.chmod(f"{OUT}/trial", 0o755)
    # 63 registers a thread: with more, a block of 1,024 threads does not fit in the GPU's 65,536.
    cu = ["nvcc", "-std=c++14", "-O3", "-maxrregcount=63", f"{HERE}/gpu/feeder.cu"]
    sh(*cu, "-o", f"{OUT}/gpu")
    sh(*cu, "--fmad=false", "-o", f"{OUT}/gpu-nofma")
    wasm = ["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "strip=symbols", "--target", "wasm32-unknown-unknown"]
    sh(*wasm, "--crate-type", "rlib", "--crate-name", "feeder", f"{HERE}/feeder/src/lib.rs", "-o", f"{OUT}/libfeeder.rlib")
    sh(*wasm, "--crate-type", "cdylib", "--crate-name", "piece", "--extern", f"feeder={OUT}/libfeeder.rlib",
       f"{HERE}/wasm/lib.rs", "-o", f"{OUT}/piece.wasm")
    for name, feeders, longer in [("one", 1, 1), ("one-long", 1, 10), ("many", 64, 1), ("many-long", 64, 10), ("fleet", 16, 1), ("fleet-long", 16, 10)]:
        sh(f"{OUT}/trial", "case", f"{HERE}/made.json", "7", str(feeders), f"{OUT}/{name}.bin", str(longer))


def go(*args):
    """What a program printed last, its wall seconds and its CPU seconds."""
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    began = time.monotonic()
    done = subprocess.run([str(a) for a in args], capture_output=True, text=True)
    wall = time.monotonic() - began
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    if done.returncode:
        sys.exit(f"{args}: {done.stderr}")
    return done.stdout.strip().split("\n"), wall, after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime


def digests(lines):
    """Each feeder's digest, or the run's."""
    each = [re.search(r"\b[0-9a-f]{16}\b", l).group(0) for l in lines if l.startswith("feeder ")]
    return each or [re.search(r"digest ([0-9a-f]{16})", lines[-1]).group(1)]


def trial(mode, case, seconds, *more):
    return go(f"{OUT}/trial", mode, f"{OUT}/{case}.bin", seconds, *more)


def gpu(case, seconds, feeders, *more, name="gpu"):
    return go(f"{OUT}/{name}", f"{OUT}/{case}.bin", seconds, feeders, *more)


def wasm(case, seconds, threads, feeders):
    return go("node", f"{HERE}/wasm/run.mjs", f"{OUT}/piece.wasm", f"{OUT}/{case}.bin", seconds, threads, feeders)


def check():
    parts = sys.argv[3:] or ["one", "one-long", "float"]
    pool = ThreadPoolExecutor(4)
    waiting = []

    def same(what, got, want, wanted=True):
        """Asks for two runs' digests, to be compared once both are in."""
        waiting.append((what, got, want, wanted))

    def ask(call, *args):
        return pool.submit(lambda: digests(call(*args)[0]))

    # From midnight to 13:00, so that the sun, the trips and the batteries are in it.
    long = 13 * 3600
    for case in [p for p in parts if p != "float"]:
        fleet = case.replace("one", "fleet")
        want = ask(trial, "one", case, long)
        same(f"{case}: one thread again", ask(trial, "one", case, long), want)
        same(f"{case}: the whole matrix", ask(trial, "matrix", case, long), want)
        same(f"{case}: in step, 4 threads", ask(trial, "step", case, 1800, 4), ask(trial, "one", case, 1800))
        same(f"{case}: windows of 60 s, 4 threads", ask(trial, "window", case, long, 4, 60), want)
        same(f"{case}: windows of 600 s, 8 threads", ask(trial, "window", case, long // 2, 8, 600), ask(trial, "one", case, long // 2))
        same(f"{case}: WebAssembly", ask(wasm, fleet, long, 1, 1), want)
        same(f"{case}: GPU, walk", ask(gpu, fleet, long, 1), want)
        same(f"{case}: GPU, matrix", ask(gpu, fleet, long, 1, "matrix"), want)
        all16 = ask(trial, "many", fleet, long, 5, "each")
        same(f"{fleet}: 16 feeders on the GPU", ask(gpu, fleet, long, 16), all16)
        same(f"{fleet}: 16 feeders in WebAssembly, 3 threads", ask(wasm, fleet, long, 3, 16), all16)
        # A fault to plant: one home's load up or down by one part in 1,024. (Its set temperature is no use for this: 2^-24
        # of a degree does not change the second in which any thermostat switches, so the run is the same.)
        row = bytearray(open(f"{OUT}/{case}.bin", "rb").read())
        row[8 * (5 + 48 + 1440 * 7 + 500 * 9 + 3)] ^= 1
        open(f"{OUT}/planted-{case}.bin", "wb").write(row)
        same(f"{case}: one bit of one home changed", ask(trial, "one", f"planted-{case}", long), want, wanted=False)
    if "float" in parts:
        lines = go(f"{OUT}/trial", "law", f"{HERE}/made.json", 86400)[0]
        print("ok   " + lines[-1], flush=True)
        real = ask(trial, "float", "one", 7200)
        same("floating point: the same order twice", ask(trial, "float", "one", 7200), real)
        same("floating point: the whole matrix", ask(trial, "float-matrix", "one", 7200), real, wanted=False)
        same("floating point: GPU, the compiler's own choice", ask(gpu, "one", 7200, 1, "float"), real, wanted=False)
        nofma = pool.submit(lambda: digests(gpu("one", 7200, 1, "float", name="gpu-nofma")[0]))
        same("floating point: GPU, no fused multiply-add", nofma, real)
    bad = 0
    for what, got, want, wanted in waiting:
        ok = (got.result() == want.result()) == wanted
        bad += not ok
        print(("ok   " if ok else "FAIL ") + what + ("" if wanted else " (must differ)"), flush=True)
    print(f"{bad} FAIL")
    return bad


def times():
    rows = []

    def add(name, call, home_seconds, repeats=2):
        got = [call() for _ in range(repeats)]
        inner = [int(float(re.search(r" ms (\d+)", g[0][-1]).group(1))) for g in got]
        wall, cpu = min(inner), min(g[2] for g in got)
        row = {"run": name, "ms": wall, "all_ms": inner, "cpu_s": round(cpu, 2), "home_seconds": home_seconds,
               "ns_a_home_second": round(wall * 1e6 / home_seconds, 3),
               "cpu_ns_a_home_second": round(cpu * 1e9 / home_seconds, 3), "said": got[0][0][-1]}
        rows.append(row)
        print(f"{name:42} {wall:7.0f} ms  {cpu:7.2f} CPU-s  {row['ns_a_home_second']:8.3f} ns  {row['cpu_ns_a_home_second']:8.3f} CPU-ns  {got[0][0][-1].split('digest')[-1][18:]}", flush=True)

    load = os.getloadavg()
    print("load", load)
    h2, noon = 7200, 13 * 3600
    add("one thread", lambda: trial("one", "one", noon), 1024 * noon)
    add("one thread, matrix", lambda: trial("matrix", "one", h2), 1024 * h2)
    for t in (2, 4, 8, 16):
        add(f"in step, {t} threads", lambda: trial("step", "one", 1800, t), 1024 * 1800)
    # To 06:30 only: the windows cost several times one thread's work.
    add("one thread, to 06:30", lambda: trial("one", "one", noon // 2), 1024 * noon // 2)
    for case in ("one", "one-long"):
        for t, w in [(1, 600), (8, 60), (8, 600), (8, 3600)]:
            add(f"{case}: windows {w} s, {t} threads", lambda: trial("window", case, noon // 2, t, w), 1024 * noon // 2, 1)
    for t in (1, 4, 8, 16):
        add(f"16 feeders, {t} threads", lambda: trial("many", "fleet", h2 if t < 8 else noon // 2, t), 16 * 1024 * (h2 if t < 8 else noon // 2))
    for n in (1, 16, 32, 64):
        add(f"GPU, {n} feeders", lambda: gpu("many", noon, n), n * 1024 * noon)
    add("GPU, 64 feeders, matrix", lambda: gpu("many", noon, 64, "matrix"), 64 * 1024 * noon)
    add("WebAssembly, one thread", lambda: wasm("many", noon, 1, 1), 1024 * noon)
    add("WebAssembly, 16 feeders on 16 threads", lambda: wasm("many", noon, 16, 16), 16 * 1024 * noon)
    json.dump({"load_before": load, "load_after": os.getloadavg(), "rows": rows}, open(f"{OUT}/times.json", "w"), indent=1)


if __name__ == "__main__":
    if len(sys.argv) < 3 or sys.argv[1] not in ("build", "check", "time"):
        sys.exit(__doc__)
    sys.exit({"build": build, "check": check, "time": times}[sys.argv[1]]() or 0)
