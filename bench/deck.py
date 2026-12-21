"""Writes the power circuit of a device file for ngspice, for any design of the family.

The circuit check in `twin/` does this too, in Rattle, for the device that it grew up with. This is a second writing of the
same thing, made without looking at part names: what a part does comes from its type, and where it stands from its nets. So
it can take a circuit that somebody else designed, and on the reference the two can be compared.

What it adds is what the first one leaves out: the relays, the varistor, the dividers that the chip reads the mains with,
the earth, and the stray capacitances that carry noise to it.
"""
import json, math, pathlib, re

UNITS = {'p': 1e-12, 'n': 1e-9, 'u': 1e-6, 'm': 1e-3, '': 1.0, 'k': 1e3, 'M': 1e6, 'G': 1e9}
BASES = ('ohm', 'mm2', 'mm3', 'degC', 'K/W', 'Hz', 'VAC', 'VDC', 'ppm', 'V', 'A', 'F', 'H', 'W', 'C', 's', 'T', 'g', 'J', '%')

# Units whose number is taken as it stands. A unit that is in no list is an error, so that no figure is read a million times too large.
COUNTS = ('', 'turns', 'pieces', 'steps', 'half-cycles', 'readings', 'operations', 'bytes', 'USD', 'h', 'A2s', 'V/us', 'W/(m')


def si(figure):
    """A figure of a device file in SI units: `[amount, mark, source]` or the amount alone."""
    text = figure[0] if isinstance(figure, list) else figure
    found = re.match(r'\s*(-?[0-9.]+(?:e-?\d+)?)\s*(\S*)', text)
    if not found:
        raise ValueError(f'{text!r} is no amount')
    number, unit = float(found[1]), found[2]
    if unit == 'mm2':
        return number * 1e-6
    if unit == 'mm3':
        return number * 1e-9
    if unit in ('mm', 'um'):
        return number * (1e-3 if unit == 'mm' else 1e-6)
    if unit == 'g':
        return number * 1e-3
    if unit == 'kg':
        return number
    if unit == '%':
        return number / 100
    if unit in ('degC', 'K/W', 'VAC', 'VDC') or unit not in UNITS and unit in BASES:
        return number
    for base in BASES:
        if unit.endswith(base) and unit[:-len(base)] in UNITS:
            return number * UNITS[unit[:-len(base)]]
    if unit in COUNTS:
        return number
    raise ValueError(f'{text!r} has a unit that nobody here knows')


# What a type of the reference does, and what a catalogue's kind means: bench/kinds.json.
_KINDS = json.loads((pathlib.Path(__file__).resolve().parent / 'kinds.json').read_text())
KINDS, CATALOGUE_KINDS = _KINDS['types'], _KINDS['catalogue']
# Which pins carry the main current, by kind: the same file.
POWER_PINS = _KINDS['power_pins']
_HERE = pathlib.Path(__file__).resolve().parent
# The circuit stations' facts: the mains, the rig, the solver's settings, parts' figures that a sheet lacks, what each
# station runs. bench/circuit.json, which the Rattle crate circuit_stations/ reads too.
CIRCUIT = json.loads((_HERE / 'circuit.json').read_text())
# Which net plays which part, and the nets of the chip's side: the family's own file.
FAMILY = json.loads((_HERE / 'family.json').read_text())
ROLES, SENSE = FAMILY['roles'], FAMILY['sense']
# A resistor of this or less joins two grounds: bench/board.json.
TIES = json.loads((_HERE / 'board.json').read_text())['ties']['value']
# The deck's own parts round the design: the mains and its rig, the probe, the chip's side and the ties to the zero.
RIG = ('mains', 'zero', 'probe', 'tie', 'chip', 'panel')


def fact(*path):
    """A fact of bench/circuit.json, as written."""
    found = CIRCUIT
    for key in path:
        found = found[key]
    return found


def amount(*path):
    """A figure of bench/circuit.json, in SI units."""
    return si(fact(*path))


class Circuit:
    """A device file with the questions that the decks ask of it."""

    def __init__(self, device):
        self.device = device
        self.parts = device['parts']
        self.types = device['types']
        self.nets = {net['name']: net for net in device['nets']}
        self.power = self._power()

    def kind(self, ref):
        name = self.parts[ref]['type']
        said = self.types.get(name, {}).get('kind')
        said = said or name
        return CATALOGUE_KINDS.get(said) or KINDS.get(said) or (said if said in KINDS.values() else 'other')

    def of(self, *kinds):
        return [ref for ref in self.parts if self.kind(ref) in kinds]

    def pins(self, ref):
        return self.parts[ref]['pins']

    def figure(self, ref, name, otherwise=None):
        """A figure of a part: from the part itself, or from its type."""
        part, kind = self.parts[ref], self.types[self.parts[ref]['type']]
        for place in (part, kind.get('model', {}), kind.get('heat', {}), kind):
            if name in place:
                return si(place[name])
        if otherwise is None:
            raise KeyError(f'{ref} ({self.parts[ref]["type"]}) has no figure {name}')
        return otherwise

    def blades(self):
        """The mains terminal's live and neutral nets: the pair that bench/kinds.json says it joins."""
        return self.joins(self.of('mains')[0])[0]

    def ends(self, ref):
        """The two power pins of a part with two of them."""
        pins, kind = self.pins(ref), self.kind(ref)
        names = POWER_PINS['ends'].get(kind)
        if names and names[0] in pins:
            return pins[names[0]], pins[names[1]]
        *tried, last = POWER_PINS['ends_otherwise']
        for first, second in tried:
            if first in pins:
                return pins[first], pins[second]
        return pins[last[0]], pins[last[1]]

    def joins(self, ref):
        """The pairs of nets that a part joins for the main current."""
        pins, kind, named = self.pins(ref), self.kind(ref), self.parts[ref]['type']
        if kind in POWER_PINS['joins']:
            return [(pins[a], pins[b]) for a, b in POWER_PINS['joins'][kind]]
        carries = POWER_PINS['carry'].get(kind)
        if carries is not None and named not in carries.get('except', []) and ('only' not in carries or named in carries['only']):
            return [self.ends(ref)]
        return []

    def _power(self):
        """The nets that the main current can reach from the panel and from the mains."""
        riding = {name for name, net in self.nets.items() if net['kind'] == 'riding'}
        found = {ROLES['panel'], ROLES['panel_return'], ROLES['line'], ROLES['neutral']}
        grown = True
        while grown:
            grown = False
            for ref in self.parts:
                for a, b in self.joins(ref):
                    if a in riding or b in riding or a is None or b is None:
                        continue
                    if (a in found) != (b in found):
                        found |= {a, b}
                        grown = True
        return found

    def panel_side(self):
        """The power nets on the panel's side of the transformers' insulation, found from the circuit and not by name."""
        found = {ROLES['panel'], ROLES['panel_return']}
        grown = True
        while grown:
            grown = False
            for ref in self.parts:
                pairs = self.joins(ref)[:1] if self.kind(ref) == 'transformer' else self.joins(ref)
                for a, b in pairs:
                    if a is None or b is None:
                        continue
                    if (a in found) != (b in found):
                        found |= {a, b}
                        grown = True
        return found

    def series(self, kinds, start, stop):
        """The parts of these kinds on the way between two nets, if there is one way."""
        seen, queue = {start}, [(start, [])]
        while queue:
            net, way = queue.pop(0)
            if net == stop:
                return way
            for ref in self.parts:
                if self.kind(ref) not in kinds:
                    continue
                for a, b in self.joins(ref):
                    for one, other in ((a, b), (b, a)):
                        if one == net and other not in seen and other is not None:
                            seen.add(other)
                            queue.append((other, way + [ref]))
        return None


def low(name):
    return name.lower().replace('-', '_').replace('+', 'p')


def beside(circuit, net, power):
    """The net itself if the deck has it, or the one that a tie joins it to. A part on the control board's ground hangs on the bridge's return."""
    if net in power:
        return net
    for ref in circuit.of('res'):
        ends = circuit.ends(ref)
        if net in ends and circuit.figure(ref, 'ohms', math.inf) <= TIES:
            other = ends[0] if ends[1] == net else ends[1]
            if other in power:
                return other
    return net


class Deck:
    def __init__(self, title):
        self.lines = [f'* {title}']
        self.models = {}
        self.elements = []      # (part, what, a, b, value): what is R, C, L, D, S, V

    def line(self, text):
        self.lines.append(text)

    def r(self, part, name, a, b, ohms):
        self.line(f'R{name} {a} {b} {ohms:.9g}')
        self.elements.append((part, 'R', a, b, ohms))

    def c(self, part, name, a, b, farads, start=0.0):
        self.line(f'C{name} {a} {b} {farads:.9g} IC={start:.6g}')
        self.elements.append((part, 'C', a, b, farads))

    def l(self, part, name, a, b, henries, start=0.0):
        self.line(f'L{name} {a} {b} {henries:.9g} IC={start:.6g}')
        self.elements.append((part, 'L', a, b, henries, f'l{name}'.lower()))

    def diode(self, part, name, a, k, forward, slope, farads, recovery):
        model = f'd{len(self.models)}'
        start = math.exp(-forward / amount('solver', 'thermal'))
        text = fact('solver', 'diode').format(saturation=start, junction=farads, recovery=recovery)
        model = self.models.setdefault(text, model)
        self.r(part, f'{name}d', a, f'{name}_j', slope)
        self.line(f'D{name} {name}_j {k} {model}')
        self.elements.append((part, 'D', a, k, slope, f'{name}_j'))

    def switch(self, part, name, a, b, gate, ohms):
        self.r(part, f'{name}s', a, f'{name}_s', ohms)
        self.line(f'S{name} {name}_s {b} {gate} 0 switch')
        self.elements.append((part, 'S', a, b, ohms, f'{name}_s'))

    def text(self, step, stop, record=0.0, longest=None, options=''):
        out = list(self.lines)
        out.append(fact('solver', 'switch'))
        out += [f'.model {name} {text}' for text, name in self.models.items()]
        out.append(fact('solver', 'options').format(options=options))
        out.append('.save all')
        out.append(f'.tran {step:.6g} {stop:.9g} {record:.9g} {longest or step:.6g} uic')
        out.append('.end')
        return '\n'.join(out) + '\n'


def varistor(circuit, ref):
    """The knee, the steepness and the series resistance of a varistor, from its voltage at 1 mA and its clamping point."""
    part, kind = circuit.parts[ref], circuit.types[circuit.parts[ref]['type']]
    model = kind.get('model', {})
    knee = si(model['knee']) if 'knee' in model else amount('defaults', 'varistor', 'knee_per_value') * float(re.match(r'[\d.]+', part.get('value', fact('defaults', 'varistor', 'value')))[0])
    clamp, amps = (si(model['clamp']), si(model['clamp_amps'])) if 'clamp' in model else (knee * amount('defaults', 'varistor', 'clamp_per_knee'), amount('defaults', 'varistor', 'clamp_amps'))
    steep = math.log(amps / amount('defaults', 'clamp', 'knee_amps')) / math.log(clamp / knee)
    # At high current its grains count as a resistor. The figures past the clamping point give it, if the sheet has them.
    ohms = amount('defaults', 'varistor', 'series')
    for name, at in fact('defaults', 'varistor', 'past'):
        if name in model:
            at = si(at)
            ohms = max(0.0, (si(model[name]) - clamp * (at / amps) ** (1 / steep)) / at)
            break
    farads = si(model['capacitance']) if 'capacitance' in model else amount('defaults', 'varistor', 'capacitance')
    return knee, steep, ohms, farads


def pieces(points):
    """A line through points for ngspice, with the longer texts broken up."""
    words = [f'{t:.12g} {v:.9g}' for t, v in points]
    rows = [' '.join(words[k:k + 6]) for k in range(0, len(words), 6)]
    return 'PWL(' + '\n+ '.join(rows) + ')'


class Run:
    """What happens in a deck."""

    def __init__(self, **how):
        self.share = 1.0            # of the rated power
        self.volts = amount('mains', 'volts')
        self.hertz = amount('mains', 'hertz')
        self.angle = 0.0            # of the mains at time 0, as a part of a turn
        self.stop = None            # each station says how long its runs last
        self.relays = {}            # ref -> list of (time, closed), or 'welded'. Without an entry it is closed
        self.converts = True        # whether the stage and the bridge run
        self.stage = 'whole'        # or 'mean': the stage's average
        self.net = 'mains'          # or 'lisn' for noise
        self.surge = None           # (volts, time)
        self.pulled = None          # when the plug is pulled
        self.off = None             # when the drivers go off
        self.quick = False          # clamp diodes that give nothing back
        self.start = None           # the link's voltage at time 0
        self.earth = False
        self.hold = None            # a steady voltage for the dividers' supply
        self.trim = None
        self.broken = None          # (net, net, ohms, time): a part that has failed shorted, from this time on
        self.lost = ()              # parts that have failed open
        self.saturated = False      # coils far past the current at which their cores give in
        self.__dict__.update(how)


def stage_figures(circuit):
    device = circuit.device
    phases = circuit.of('fet-low')
    transformers = circuit.of('transformer')
    stage = device['stage']
    return {
        'phases': len(phases), 'switches': phases, 'transformers': transformers,
        'magnetising': si(stage['magnetising']), 'turns': si(stage['secondary']) / si(stage['primary']),
        'switching': si(stage['switching']), 'share': si(stage['share']), 'leak': si(stage['leak']), 'between': si(stage['between']),
    }


def write(circuit, run, title):
    """The deck of one run."""
    d, device, stage = Deck(title), circuit.device, stage_figures(circuit)
    power = circuit.power
    # Each side has a net that other voltages are measured from. Without an earth in the deck, both are the zero.
    zero = {ROLES['panel_return']: '0' if not run.earth else low(ROLES['panel_return']), ROLES['neutral']: low(ROLES['neutral'])}
    node = lambda net: zero.get(net, low(net))
    peak = run.volts * math.sqrt(2)
    turn = 2 * math.pi * run.hertz
    mains_now = peak * math.sin(2 * math.pi * run.angle)
    link = abs(mains_now) if run.start is None else run.start
    watts = si(device['rating']['power']) * run.share * (run.trim or 1.0)
    period = 1 / stage['switching']
    off = run.off if run.off is not None else run.stop + 1
    panel_volts = si(device['panel']['best_voltage'])
    rest = si(device['control']['rest'])
    half = 0.5 / run.hertz

    # The mains.
    blade_l, blade_n = circuit.blades()
    d.line(f'Bmains mains earth V={peak:.9g}*sin({turn:.9g}*time+{2 * math.pi * run.angle:.9g})')
    d.line(f'Rearth earth 0 {amount("mains", "earth"):.9g}')
    plug_l, plug_n = 'plug_l', 'plug_n'
    if run.net == 'lisn':
        # The network that a radio-noise test puts between: 50 uH in each line, and 50 ohm to earth behind a capacitor.
        for side, far in ((plug_l, 'mains'), (plug_n, 'earth')):
            d.r('mains', f'{side}m', far, f'{side}_m', amount('lisn', 'series'))
            d.l('mains', f'{side}', f'{side}_m', side, amount('lisn', 'inductance'))
            d.c('mains', f'{side}x', side, f'{side}_50', amount('lisn', 'coupling'), 0.0)
            d.r('mains', f'{side}x', f'{side}_50', 'earth', amount('lisn', 'load'))
    else:
        d.r('mains', 'mains', 'mains', 'mains_l', si(device['mains']['resistance']))
        # A test house keeps the surge out of the mains with a coil of 1.5 mH.
        d.l('mains', 'mains', 'mains_l', plug_l, amount('surge', 'decoupling') if run.surge else si(device['mains']['inductance']))
        if run.surge:
            # The generator of the combination wave (IEC 61000-4-5), coupled to the line through 18 uF. Run alone in ngspice, it
            # gives 1.5/51 us on an open end and 6.8/17 us into a short, with 2.2 ohm between the two. The standard asks for 1.2/50
            # and 8/20 us within 30 and 20 %, and 2 ohm within 10 %.
            volts, at = run.surge
            fires = pieces([(0, 0), (at, 0), (at + amount('surge', 'fires'), 1)])
            for text in fact('surge', 'generator'):
                d.line(text.format(charged=volts / amount('surge', 'charge_share'), fires=fires, line=plug_l, line_start=-mains_now))
        d.r('mains', 'mainsn', 'earth', plug_n, amount('mains', 'blade'))
    if run.pulled is not None:
        d.line(f'Vplug plug 0 {pieces([(0, 1), (run.pulled, 1), (run.pulled + amount("mains", "parting"), 0)])}')
        d.switch('mains', 'plugl', plug_l, low(blade_l), 'plug', amount('mains', 'blade'))
        d.switch('mains', 'plugn', plug_n, node(blade_n), 'plug', amount('mains', 'blade'))
        # Somebody's probe on the blades.
        d.r('probe', 'blades', low(blade_l), node(blade_n), amount('mains', 'probe'))
        d.r('probe', 'blade', node(blade_n), '0', amount('mains', 'probe'))
    else:
        d.r('mains', 'plugl', plug_l, low(blade_l), amount('mains', 'blade'))
        d.r('mains', 'plugn', plug_n, node(blade_n), amount('mains', 'blade'))

    # What the control code orders: a half-sine of current, so the switches' time goes with the sine.
    def asks(t):
        """The share of the peak power at this time, and which way round the bridge stands."""
        angle = (run.angle + run.hertz * t) % 1.0
        into = (angle % 0.5) / run.hertz
        rests = into < rest or into > half - rest
        return math.sin(2 * math.pi * angle) ** 2, 0 if rests else (1 if angle < 0.5 else -1)

    top = 2 * watts / stage['share']
    runs = run.converts
    k = 0
    for ref in stage['switches'] if run.stage == 'whole' else []:
        edge = fact('drive', 'edge')
        points, t = [(0.0, 0.0)], k * period / stage['phases'] + fact('drive', 'lead')
        while runs and t < min(run.stop, off):
            ask, side = asks(t)
            on = math.sqrt(2 * stage['magnetising'] * ask * top * period / stage['phases']) / panel_volts if side else 0.0
            if on > fact('drive', 'least'):
                end = min(t + on, off)
                points += [(t, 0), (t + edge, 1), (end + edge, 1), (end + 2 * edge, 0)]
            t += period
        d.line(f'V{low(ref)}g {low(ref)}_g 0 {pieces(points)}')
        k += 1

    closures = circuit.of('fet-high')
    for way in (1, -1):
        points, t, last = [(0.0, 0.0)], 0.0, 0
        while t < run.stop:
            on = 1 if runs and t < off and asks(t)[1] == way else 0
            if on != last:
                points += [(t + fact('drive', 'after'), last), (t + fact('drive', 'rise'), on)]
                last = on
            t += fact('drive', 'step')
        d.line(f'Vway{"p" if way > 0 else "n"} way{"p" if way > 0 else "n"} 0 {pieces(points)}')
    # Which line each half of the bridge feeds: the one whose filter leads to the live terminal is the first.
    link_net, middle = ROLES['link'], {}
    for ref in closures:
        drain, source_ = circuit.ends(ref)
        middle.setdefault(source_ if drain == link_net else drain, []).append(ref)
    path = tuple(ROLES['path'])
    to_line = [net for net in middle if circuit.series(path, net, blade_l) is not None]

    # The nets inside a row of resistors, such as a bleeder's. Those of the chip's dividers are written further down.
    inside = {name for name, net in circuit.nets.items() if net['kind'] == 'divided'}
    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    reads = tuple(fact('nets', 'reads').values())
    chain = {circuit.pins(chip).get(pin) for pin in reads} - {None} if chip else set()
    sensed = len(chain) + 1
    while chain and len(chain) != sensed:
        sensed = len(chain)
        for ref in circuit.of('res'):
            a, b = circuit.ends(ref)
            chain |= {b} if a in chain and b in inside else {a} if b in chain and a in inside else set()
    inside -= chain

    panel_nets = {ROLES['panel'], ROLES['panel_return']}
    off_panel = {ROLES['link'], ROLES['link_return'], *fact('nets', 'filter')}
    for ref in circuit.parts:
        kind, pins, name = circuit.kind(ref), circuit.pins(ref), low(ref)
        whole = run.stage == 'whole'
        if ref in run.lost:
            continue
        if kind == 'panel' and whole:
            panel = device['panel']
            open_, best = si(panel['open_voltage']), si(panel['best_voltage'])
            short, amps = si(panel['short_current']), si(panel['best_current'])
            bend = (open_ - best) / -math.log(1 - amps / short)
            plus, minus = node(ROLES['panel']), node(ROLES['panel_return'])
            d.line(f'B{name} {minus} {plus} I={short * run.share:.6g}*(1-exp((v({plus})-{("v(" + minus + ")") if run.earth else "0"}-{open_})/{bend:.6g}))')
            if run.earth:
                d.c('panel', 'frame', minus, 'earth', amount('panel', 'frame'), 0.0)
        elif kind == 'cap':
            a, b = (beside(circuit, net, power) for net in circuit.ends(ref))
            if a not in power or b not in power:
                continue
            on_panel = {a, b} <= panel_nets or any(net in panel_nets for net in (a, b)) and not ({a, b} & off_panel)
            if on_panel and not whole:
                continue
            farads = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'capacitance')
            series = circuit.figure(ref, 'series', amount('defaults', 'cap', 'series'))
            if {a, b} == panel_nets:
                start = panel_volts if a == ROLES['panel'] else -panel_volts
            elif a == link_net or b == link_net:
                start = link if a == link_net else -link
            elif on_panel:
                start = amount('panel', 'charged') if b == ROLES['panel'] else -amount('panel', 'charged')
            else:
                start = 0.0 if run.start is not None else mains_now * (1 if circuit.series(path, a, blade_l) is not None else -1)
                if not ({a, b} & {net for net in power if circuit.series(path, net, blade_l) is not None}) or ROLES['panel_return'] in (a, b):
                    start = 0.0
            d.r(ref, name, node(a), f'{name}_c', max(series, amount('defaults', 'cap', 'least_series')))
            d.c(ref, name, f'{name}_c', node(b), farads, start)
        elif kind == 'transformer' and whole:
            lm, ratio = stage['magnetising'], stage['turns']
            figure = lambda key: circuit.figure(ref, key, amount('defaults', 'transformer', key))
            damping = amount('defaults', 'transformer', 'damping')
            # The primary, from the panel's end to the switch's, and the secondary, from its out end to its return: the
            # first two pairs that bench/kinds.json says it joins.
            (top, switch), (out, back) = circuit.joins(ref)[:2]
            d.r(ref, f'{name}p', node(top), f'{name}_1', figure('primary_ohms'))
            d.l(ref, f'{name}k', f'{name}_1', f'{name}_2', lm * stage['leak'])
            d.l(ref, f'{name}m', f'{name}_2', node(switch), lm)
            d.r(ref, f'{name}c', f'{name}_2', node(switch), figure('core'))
            d.r(ref, f'{name}w', node(out), f'{name}_w', damping)
            d.c(ref, f'{name}w', f'{name}_w', node(back), figure('winding'))
            # The two windings lie on each other along their length, so half of their capacitance is at each end.
            d.r(ref, f'{name}x', node(top), f'{name}_x', damping)
            d.c(ref, f'{name}x', f'{name}_x', node(back), stage['between'] / 2)
            d.r(ref, f'{name}y', node(switch), f'{name}_y', damping)
            d.c(ref, f'{name}y', f'{name}_y', node(out), stage['between'] / 2)
            d.line(f'V{name}i {name}_3 {name}_4 0')
            d.r(ref, f'{name}s', f'{name}_4', node(out), figure('secondary_ohms'))
            d.line(f'E{name} {name}_3 {node(back)} {name}_2 {node(switch)} {-ratio:.9g}')
            d.line(f'F{name} {name}_2 {node(switch)} V{name}i {-ratio:.9g}')
        elif kind == 'fet-low' and whole:
            drain, source_ = circuit.ends(ref)
            d.switch(ref, name, node(drain), node(source_), f'{name}_g', circuit.figure(ref, 'on_hot', 0) or circuit.figure(ref, 'on'))
            d.diode(ref, f'{name}b', node(source_), node(drain), circuit.figure(ref, 'body', amount('defaults', kind, 'body')), amount('defaults', kind, 'body_slope'), circuit.figure(ref, 'output'), 0.0)
            if run.earth:
                # Its tab, its copper and a soft pad lie against the box, and the box stands at earth.
                d.c(ref, f'{name}box', node(drain), 'earth', amount('defaults', kind, 'box'))
        elif kind == 'fet-high':
            drain, source_ = circuit.ends(ref)
            net = source_ if drain == link_net else drain
            upper = drain == link_net
            way = 'wayp' if (net in to_line) == upper else 'wayn'
            d.switch(ref, name, node(drain), node(source_), way, circuit.figure(ref, 'on_hot', 0) or circuit.figure(ref, 'on'))
            d.diode(ref, f'{name}b', node(source_), node(drain), circuit.figure(ref, 'body', amount('defaults', kind, 'body')), amount('defaults', kind, 'body_slope'), circuit.figure(ref, 'output'), 0.0)
        elif kind == 'diode':
            a, k_ = circuit.ends(ref)
            if a not in power or k_ not in power or not whole:
                continue
            recovery = circuit.figure(ref, 'recovery', amount('defaults', 'diode', 'recovery'))
            d.diode(ref, name, node(a), node(k_), circuit.figure(ref, 'forward'), circuit.figure(ref, 'slope', amount('defaults', 'diode', 'slope')), circuit.figure(ref, 'junction'), amount('defaults', 'diode', 'quick') if run.quick and recovery else recovery)
        elif kind == 'coil':
            a, b = circuit.ends(ref)
            henries = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'inductance')
            d.r(ref, name, node(a), f'{name}_l', circuit.figure(ref, 'series'))
            # A core that has given in leaves about the coil's own air.
            d.l(ref, name, f'{name}_l', node(b), henries * (amount('defaults', 'coil', 'saturated') if run.saturated else 1.0))
            d.r(ref, f'{name}c', f'{name}_l', node(b), circuit.figure(ref, 'core', amount('defaults', 'coil', 'core')))
        elif kind == 'choke':
            # Two coupled windings. What the mains' current sees is their leakage, and noise to earth sees all of it.
            henries = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'inductance')
            leak = circuit.figure(ref, 'leak', 0) or (si(device['filter']['choke_leak']) if 'choke_leak' in device.get('filter', {}) else henries * amount('defaults', 'choke', 'leak_share'))
            series = circuit.figure(ref, 'series')
            # Its two windings: the pairs that bench/kinds.json says it joins.
            for side, (start_, end) in zip(('a', 'b'), circuit.joins(ref)):
                d.r(ref, f'{name}{side}', node(start_), f'{name}_{side}', series)
                d.l(ref, f'{name}{side}', f'{name}_{side}', node(end), henries)
                d.r(ref, f'{name}{side}c', f'{name}_{side}', node(end), amount('defaults', 'choke', 'damping'))
                d.c(ref, f'{name}{side}', f'{name}_{side}', node(end), circuit.figure(ref, 'winding', amount('defaults', 'choke', 'winding')))
            d.line(f'K{name} L{name}a L{name}b {1 - leak / 2 / henries:.9g}')
        elif kind == 'fuse' and circuit.joins(ref):
            # A fuse that carries the main current, as bench/kinds.json says which do.
            a, b = circuit.ends(ref)
            d.r(ref, name, node(a), node(b), circuit.figure(ref, 'series', amount('defaults', 'fuse', 'series')))
        elif kind == 'relay':
            a, b = circuit.ends(ref)
            when = run.relays.get(ref, [(0.0, True)])
            if when == 'welded':
                when = [(0.0, True)]
            points = [(0.0, 1.0 if when[0][0] <= 0 and when[0][1] else 0.0)]
            for t, closed in when:
                if t > 0:
                    points += [(t, points[-1][1]), (t + amount('defaults', 'relay', 'moves'), 1.0 if closed else 0.0)]
            d.line(f'V{name}k {name}_k 0 {pieces(points)}')
            d.switch(ref, name, node(a), node(b), f'{name}_k', circuit.figure(ref, 'contact', 0) or circuit.figure(ref, 'contact_ohms', amount('defaults', 'relay', 'contact_ohms')))
            d.c(ref, name, node(a), node(b), amount('defaults', 'relay', 'across'))
        elif kind in ('varistor', 'tvs'):
            a, b = circuit.ends(ref)
            if kind == 'varistor':
                knee, steep, ohms, farads = varistor(circuit, ref)
            else:
                knee, clamp, amps = circuit.figure(ref, 'breakdown'), circuit.figure(ref, 'clamp'), circuit.figure(ref, 'clamp_amps')
                steep, ohms, farads = amount('defaults', 'tvs', 'steep'), max(0.0, (clamp - knee * amount('defaults', 'tvs', 'knee_margin')) / amps), amount('defaults', 'tvs', 'capacitance')
            d.r(ref, name, node(a), f'{name}_v', max(ohms, amount('defaults', 'clamp', 'least_series')))
            d.line(f'B{name} {name}_v {node(b)} ' + fact('defaults', 'clamp', 'law').format(across=f'{name}_v,{node(b)}', knee=knee, steep=steep))
            d.elements.append((ref, 'V', f'{name}_v', node(b), knee, node(a), ohms))
            live = circuit.series(('fuse',), a, blade_l) is not None
            d.c(ref, name, f'{name}_v', node(b), farads, (mains_now if live else link if a == link_net else 0.0))
        elif kind == 'res':
            a, b = circuit.ends(ref)
            ohms = circuit.figure(ref, 'ohms', 0.0)
            # A resistor that carries the main current, as bench/kinds.json says which do, is in every deck.
            spans = {a, b} <= power | inside or bool(circuit.joins(ref))
            if spans and (whole or not {a, b} & panel_nets) and ohms:
                d.r(ref, name, node(a), node(b), ohms)

    for ref in circuit.parts:
        if circuit.kind(ref) == 'other' and len({net for net in circuit.pins(ref).values() if net in power}) > 1:
            raise ValueError(f'{ref} is of type {circuit.parts[ref]["type"]}, and no deck has a model of that')

    # The dividers that the chip reads the mains and the link with, on its own ground, and the diodes inside its pins.
    ground, supply = low(SENSE['ground']), low(SENSE['supply'])
    d.r('tie', ground, ground, node(ROLES['link_return']), amount('chip', 'tie'))
    d.line(f'V{supply} {supply} {ground} {amount("chip", "supply"):.9g}')
    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    sense = {circuit.pins(chip).get(pin) for pin in reads} - {None} if chip else set()
    between = set()
    for ref in circuit.of('res'):
        a, b = circuit.ends(ref)
        for one, other in ((a, b), (b, a)):
            if one in sense and circuit.nets.get(other, {}).get('kind') == 'divided':
                between.add(other)
    for ref in circuit.of('res'):
        a, b = circuit.ends(ref)
        if {a, b} & (sense | between) and circuit.figure(ref, 'ohms', 0.0):
            names = {SENSE['ground']: ground, SENSE['supply']: supply}
            d.r(ref, low(ref), names.get(a, node(a)), names.get(b, node(b)), circuit.figure(ref, 'ohms'))
    for net in sorted(sense):
        d.line(f'Desd{low(net)}a {ground} {low(net)} esd')
        d.line(f'Desd{low(net)}b {low(net)} {supply} esd')
        d.c('chip', f'pin{low(net)}', low(net), ground, amount('chip', 'pin'))
    if sense:
        d.models[fact('solver', 'esd')] = 'esd'

    if run.stage == 'mean':
        # The stage's average: the power that the control code asks for, into the link.
        angle = f'sin({turn:.9g}*time+{2 * math.pi * run.angle:.9g})'
        live = 1 if runs else 0
        into, back = low(ROLES['link']), low(ROLES['link_return'])
        least, drop = fact('drive', 'least_link'), fact('drive', 'drop')
        d.line(f'Bstage {back} {into} I={live}*(time<{off:.9g} ? 1 : 0)*min({2 * watts:.6g}*{angle}*{angle}/(max(v({into})-v({back}),{least:g})+{drop:g}),{2 * watts / peak * fact("drive", "most_share"):.6g})')
    if run.broken:
        one, other, ohms, at = run.broken
        d.line(f'Vbroken broken 0 {pieces([(0, 0), (at, 0), (at + fact("stations", "broken", "onset"), 1)])}')
        d.switch('broken', 'broken', node(one), node(other), 'broken', ohms)
    # Both sides have to hang on the zero somehow.
    d.r('zero', 'float', low(ROLES['link_return']), '0', amount('mains', 'float'))
    if run.earth:
        d.r('zero', 'float2', low(ROLES['panel_return']), '0', amount('mains', 'float'))
    return d
