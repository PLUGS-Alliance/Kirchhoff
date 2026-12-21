"""The specification side of the Bench, kept apart from the design and from the grader.

Three things meet when a design is graded, and each lives in its own place:

- the **design**: a device file such as `devices/micro-inverter.json`, or a hand-in that `family/` turns into one.
  It says what the device is, and what settings it carries. It says no limit that it is judged against.
- the **specification**: PLUGS's class specification, in PLUGS's own repository, pinned here by commit and sha256 in
  `requirements/specification.json`, and our reading of it as figures a program can grade against, in
  `requirements/limits/CLASS.json`. A limit is read from there, by its key, and from nowhere else.
- the **grader**: the twin's test stations and design checks, and the Bench's Python stations. They read a design and
  a profile of limits, and say what holds.

A profile is one column of the class's `settings_by_utility`: a utility's own settings, over the class's figures. The
first profile is the default.

    python3 bench/spec.py check                                 # the pin, PLUGS's files and the limits file agree
    python3 bench/spec.py limits [--profile NAME]               # every limit of one profile, in SI units
    python3 bench/spec.py compose DESIGN OUT [--profile NAME]   # the design with the limits that the twin reads
    python3 bench/spec.py profiles                              # the profiles there are

Each takes `--class CLASS` for a class other than the pinned one: its pin is `requirements/specifications/CLASS.json`.
`compose` takes the class that the design names, if it names one.

`compose` writes what the twin is run on: the design's own file, with the specification's `rules` added, and each
profile's rules beside the design's settings for it. The design file in the repository holds none of them.
"""
import argparse, copy, hashlib, json, os, pathlib, re, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
PIN = ROOT / 'requirements' / 'specification.json'

PREFIX = {'p': 1e-12, 'n': 1e-9, 'u': 1e-6, 'm': 1e-3, '': 1.0, 'k': 1e3, 'M': 1e6, 'G': 1e9}
BASES = ('Hz', 'V', 'A', 'W', 's', 'ohm', 'F', 'H', 'J', 'A2s', 'VA', 'Wh')
PLAIN = ('degC', 'K', 'readings', 'half-cycles', 'cycles', 'x')


class Refused(Exception):
    """The specification can't be read as pinned. Nothing is graded against it."""


def limits_path(cls):
    """Where our reading of a class as figures is, from the repository's root: `requirements/limits/CLASS.json`. The
    Specification port says it, and every Python reader asks here; //spec/pinned's
    `limits_path` is its Rattle port, which the engine and the stages ask."""
    return f'requirements/limits/{cls}.json'


def pin_path(cls=None):
    """The pin of a class: `requirements/specification.json` for no class and for the class it names, else
    `requirements/specifications/CLASS.json`. A class with no pin is refused, never graded against another's."""
    pinned = json.loads(PIN.read_text())['class']
    if not cls or cls == pinned:
        return PIN
    own = ROOT / 'requirements' / 'specifications' / f'{cls}.json'
    if '/' in cls or not own.exists():
        raise Refused(f"no pin for the {cls} class: {PIN.relative_to(ROOT)} names the {pinned} class, and there is no {own.relative_to(ROOT)}")
    return own


def amount(figure):
    """A figure in SI units: `[amount, mark, source]` or the amount alone, such as "160 ms", "5 %" or "61.2 Hz"."""
    text = figure[0] if isinstance(figure, list) else figure
    found = re.match(r'\s*(-?[0-9.]+(?:e-?\d+)?)\s*(\S*)\s*$', str(text))
    if not found:
        raise ValueError(f'{text!r} is no amount')
    number, unit = float(found[1]), found[2]
    if unit == '%':
        return number / 100
    if unit in PLAIN or unit == '':
        return number
    if unit == 'min':
        return number * 60
    if unit == 'h':
        return number * 3600
    for base in sorted(BASES, key=len, reverse=True):
        if unit.endswith(base) and unit[:-len(base)] in PREFIX:
            return number * PREFIX[unit[:-len(base)]]
    raise ValueError(f'{text!r} has a unit that this reader does not know')


def plugs_repository():
    """Where PLUGS's repository is: $PLUGS_REPOSITORY, or a folder named plugs beside this one."""
    named = os.environ.get('PLUGS_REPOSITORY')
    for place in ([pathlib.Path(named)] if named else []) + [ROOT.parent / 'plugs', ROOT.parent.parent / 'plugs']:
        if (place / '.git').exists():
            return place
    return None


def pinned_files(pin, strict=True):
    """PLUGS's files at the pinned commit, each checked against its sha256. Returns {path: bytes} and how it was checked."""
    repository = plugs_repository()
    if repository is None:
        if strict:
            raise Refused('PLUGS\'s repository is not here, so the pinned specification can\'t be checked. Set PLUGS_REPOSITORY.')
        return {}, 'not checked: no copy of PLUGS\'s repository'
    found = {}
    for path, want in pin['files'].items():
        done = subprocess.run(['git', '-C', str(repository), 'show', f"{pin['commit']}:{path}"], capture_output=True)
        if done.returncode != 0:
            raise Refused(f"{path} is not at {pin['commit']} in {repository}: {done.stderr.decode()[:200]}")
        got = hashlib.sha256(done.stdout).hexdigest()
        if got != want:
            raise Refused(f"{path} at {pin['commit']} has sha256 {got[:12]}, and the pin says {want[:12]}")
        found[path] = done.stdout
    return found, f"checked: {len(found)} files at {pin['repository']}@{pin['commit']}, each by sha256"


class Spec:
    """One revision of one class's specification, as a program grades against it."""

    def __init__(self, pin, limits, files, checked):
        self.pin, self.limits, self.files, self.checked = pin, limits, files, checked
        self.cls = pin['class']
        self.order = list(limits['profiles'])
        self.default = limits.get('default') or self.order[0]

    # ---- what it says ----

    def line(self):
        return f"{self.pin['name']}, {self.pin['class']} {self.pin['rev']}, {self.pin['repository']}@{self.pin['commit']}"

    def class_document(self):
        path = f"specification/classes/{self.cls}.json"
        return json.loads(self.files[path]) if path in self.files else None

    def profile(self, name=None):
        name = name or self.default
        if name not in self.limits['profiles']:
            raise Refused(f'no profile {name!r} in the {self.cls} class; there are {", ".join(self.order)}')
        return name, self.limits['profiles'][name]

    def rules(self, name=None):
        """The rules of one profile: the class's figures, with the profile's own over them."""
        name, profile = self.profile(name)
        out = copy.deepcopy(self.limits['rules'])
        out.update(copy.deepcopy(profile.get('rules') or {}))
        return out

    def limit(self, key, name=None):
        """One limit in SI units, by its key. A key that the specification lacks is refused, never guessed."""
        rules = self.rules(name)
        if key in rules:
            return amount(rules[key])
        bench = self.limits.get('bench') or {}
        if key in bench:
            return amount(bench[key])
        raise Refused(f'the {self.cls} class has no limit {key!r}')

    def figure(self, key, name=None):
        """The figure as written, `[amount, mark, source]`."""
        rules = self.rules(name)
        return rules.get(key) or (self.limits.get('bench') or {}).get(key)

    def table(self, key):
        """A table of the bench part, such as a limit line over frequency, as written."""
        return (self.limits.get('tables') or {})[key]

    def row(self, key):
        """The row of the class specification that a limit comes from, such as H9."""
        return (self.limits.get('rows') or {}).get(key)

    # ---- what the twin is run on ----

    def compose(self, design, name=None):
        """A copy of the design with the specification's rules in it, as the twin reads them.

        `rules` is the chosen profile's. Each profile that the design carries settings for gets the specification's own
        rules beside them, so the twin can judge each one."""
        name, _ = self.profile(name)
        out = copy.deepcopy(design)
        if out.get('class') and out['class'] != self.cls:
            raise Refused(f"the design is of the {out['class']} class, and this is the specification of the {self.cls} class")
        if 'rules' in out:
            raise Refused('the design file holds its own rules. A design says what it is and what it carries; its limits come from the specification')
        out['rules'] = self.rules(name)
        carried = out.get('profiles') or {}
        for other in carried.get('order', []):
            if other in carried and other in self.limits['profiles']:
                carried[other]['rules'] = copy.deepcopy(self.limits['profiles'][other].get('rules') or {})
        out['graded_against'] = {'specification': self.line(), 'profile': name, 'limits': self.limits_name(), 'checked': self.checked}
        return out

    def limits_name(self):
        named = limits_path(self.cls)
        return f"{named}@" + hashlib.sha256((ROOT / named).read_bytes()).hexdigest()[:12]


def load(cls=None, strict=True):
    """The pinned specification of a class, checked. `strict=False` lets a run go on without PLUGS's repository at hand,
    and says so in what it writes."""
    named = pin_path(cls)
    pin = json.loads(named.read_text())
    if cls and cls != pin['class']:
        raise Refused(f"{named.relative_to(ROOT)} names the {pin['class']} class, not {cls}")
    path = ROOT / limits_path(pin['class'])
    if not path.exists():
        raise Refused(f'no limits file for the {pin["class"]} class at {path.relative_to(ROOT)}')
    limits = json.loads(path.read_text())
    if isinstance(limits.get('class'), str) and limits['class'] != pin['class']:
        raise Refused(f"{path.relative_to(ROOT)} is of the {limits['class']} class, and the pin names the {pin['class']} class")
    of = limits.get('of') or {}
    if of.get('file') not in pin['files'] or of.get('sha256') != pin['files'][of.get('file')]:
        raise Refused(f"{path.relative_to(ROOT)} was read from {of.get('file')} with sha256 {str(of.get('sha256'))[:12]}, and the pin names other files")
    files, checked = pinned_files(pin, strict)
    return Spec(pin, limits, files, checked)


_LOADED = {}
ACTIVE = {'profile': None}


def use(profile):
    """The profile that this run grades under; with none set, the default. `bench/grade.py` set it until 21 December 2026,
    and nothing does now. Every Python grader reads its limits through `L`."""
    ACTIVE['profile'] = default().profile(profile)[0]
    return ACTIVE['profile']


def L(key):
    """One limit, in SI units, under the profile this run grades under."""
    return default().limit(key, ACTIVE['profile'])


def T(key):
    """One table of the Bench's own, as written."""
    return default().table(key)['values']


def default(strict=False, cls=None):
    """The pinned specification, loaded once a run. The graders call this. `cls` is for a design of another class."""
    if (strict, cls) not in _LOADED:
        _LOADED[strict, cls] = load(cls, strict=strict)
    return _LOADED[strict, cls]


DEVICE = ROOT / 'devices' / 'micro-inverter.json'


def composed_data(design, profile=None, strict=False):
    """The design with the specification's rules beside it. A design that holds rules already was composed before, and
    comes back as it is."""
    if 'rules' in design:
        return design
    return default(strict, design.get('class')).compose(design, profile)


def composed_path(design_path=DEVICE, folder=None, profile=None, strict=False):
    """A file of the design composed with the specification, for a program that reads the rules from the device file, as
    the twin does. It is written to FOLDER (out/composed/ by default) under the design's own name, and its path returned.
    A design file that holds rules already is returned as it is."""
    design_path = pathlib.Path(design_path)
    design = json.loads(design_path.read_text())
    if 'rules' in design:
        return design_path
    folder = pathlib.Path(folder) if folder else ROOT / 'out' / 'composed'
    out = folder / design_path.name
    if out.resolve() == design_path.resolve():
        raise Refused(f'composing {design_path} would write over it')
    folder.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(composed_data(design, profile, strict), indent=2, ensure_ascii=False) + '\n')
    return out


def compose_file(design_path, out_path, profile=None, strict=False):
    design = json.loads(pathlib.Path(design_path).read_text())
    spec = default(strict, design.get('class'))
    out = pathlib.Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(spec.compose(design, profile), indent=2, ensure_ascii=False) + '\n')
    return out


def check(cls=None):
    """Whether the pin, PLUGS's files and the limits file agree, and the limits file covers what it should."""
    spec = load(cls, strict=True)
    problems = []
    document = spec.class_document()
    rows = {r['id'] for r in document.get('hard', [])} | {m.get('id') for m in document.get('merit', []) if isinstance(m, dict)}
    common = json.loads(spec.files['specification/common.json']) if 'specification/common.json' in spec.files else {}
    rows |= {r['id'] for r in common.get('hard', [])}
    for key, row in (spec.limits.get('rows') or {}).items():
        row = str(row)
        if row.startswith(('method', 'ours')):
            continue
        for one in re.findall(r'[A-Z]+\d+', row) or [row]:
            if one not in rows:
                problems.append(f'{key} names row {one}, which the class does not have')
    for key in list(spec.limits['rules']) + list(spec.limits.get('bench') or {}) + list(spec.limits.get('tables') or {}):
        if key not in (spec.limits.get('rows') or {}):
            problems.append(f'{key} names no row of the class, and is not marked ours or method')
    for name in spec.order:
        for key, figure in spec.rules(name).items():
            try:
                amount(figure)
            except ValueError as why:
                problems.append(f'{name}: {key}: {why}')
    columns = set()
    for table in (document.get('settings_by_utility') or {}).values():
        if isinstance(table, list):
            for row in table:
                columns |= set(row) - {'when'}
    for name, profile in spec.limits['profiles'].items():
        if profile.get('column') and profile['column'] not in columns and not any(profile['column'] in c for c in columns):
            problems.append(f"profile {name} reads column {profile['column']!r}, which settings_by_utility does not have")
    return spec, problems


def main():
    ask = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ask.add_argument('what', choices=('check', 'limits', 'compose', 'profiles'))
    ask.add_argument('paths', nargs='*')
    ask.add_argument('--profile')
    ask.add_argument('--class', dest='cls', help='a class other than the one that requirements/specification.json names')
    said = ask.parse_args()
    try:
        if said.what == 'check':
            spec, problems = check(said.cls)
            print(spec.line())
            print(spec.checked)
            print(f"limits: {spec.limits_name()}, {len(spec.limits['rules'])} rules, {len(spec.limits.get('bench') or {})} more for the Bench, {len(spec.order)} profiles")
            for p in problems:
                print('PROBLEM', p)
            sys.exit(1 if problems else 0)
        spec = default(strict=False, cls=said.cls)
        if said.what == 'profiles':
            for name in spec.order:
                p = spec.limits['profiles'][name]
                print(f"{name:16} {p.get('title', '')}{'  (default)' if name == spec.default else ''}  {len(p.get('rules') or {})} rules of its own")
        elif said.what == 'limits':
            name, _ = spec.profile(said.profile)
            for key, figure in sorted(spec.rules(name).items()):
                print(f'{key:24} {amount(figure):<12.6g} {figure[0]:>12}  {spec.row(key) or "":10} {figure[2][:70]}')
            for key, figure in sorted((spec.limits.get('bench') or {}).items()):
                print(f'{key:24} {amount(figure):<12.6g} {figure[0]:>12}  {spec.row(key) or "":10} {figure[2][:70]}')
        elif said.what == 'compose':
            if len(said.paths) != 2:
                raise SystemExit('compose DESIGN OUT')
            print(compose_file(said.paths[0], said.paths[1], said.profile))
    except Refused as why:
        raise SystemExit(f'refused: {why}')


if __name__ == '__main__':
    main()
