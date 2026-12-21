"""Writes the power circuit of a device file for ngspice, for any design of the family.

The circuit room in `twin/` does this too, in Rattle, for the device that it grew up with. This is a second writing of the
same thing, made without looking at part names: what a part does comes from its type, and where it stands from its nets. So
it can take a circuit that somebody else designed, and on the reference the two can be compared.

What it adds is what the first one leaves out: the relays, the varistor, the dividers that the chip reads the mains with,
the earth, and the stray capacitances that carry noise to it.
"""
import json, math, re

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


# What a type of the reference does. A type of the catalogue says it itself, under `kind`.
KINDS = {
    'panel-terminal': 'panel', 'mains-terminal': 'mains', 'bulk': 'cap', 'mlcc-100V': 'cap', 'mlcc-250V': 'cap', 'film-x2': 'cap',
    'film-x2-small': 'cap', 'cap-y': 'cap', 'mlcc-50V': 'cap', 'mlcc-25V': 'cap', 'flyback': 'transformer', 'flyback-sense': 'transformer',
    'fet-200': 'fet-low', 'fet-600': 'fet-high', 'diode-sic': 'diode', 'diode-fast': 'diode', 'resistor-3W': 'res', 'shunt': 'res',
    'chip-1206': 'res', 'chip-0603': 'res', 'chip-0805': 'res', 'coil': 'coil', 'choke': 'choke', 'fuse': 'fuse', 'varistor': 'varistor',
    'relay': 'relay', 'tvs': 'tvs', 'fet-small': 'fet-small', 'thermistor': 'thermistor', 'controller': 'controller',
}
CATALOGUE_KINDS = {'bulk': 'cap', 'film-x2': 'cap', 'cap-y': 'cap', 'diode-out': 'diode', 'diode-clamp': 'diode'}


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

    def ends(self, ref):
        """The two power pins of a part with two of them."""
        pins, kind = self.pins(ref), self.kind(ref)
        names = {'relay': ('C1', 'C2'), 'fet-low': ('D', 'S'), 'fet-high': ('D', 'S'), 'fet-small': ('D', 'S'), 'diode': ('A', 'K'), 'tvs': ('1', '2')}.get(kind)
        if names and names[0] in pins:
            return pins[names[0]], pins[names[1]]
        if '+' in pins:
            return pins['+'], pins['-']
        return pins['1'], pins['2']

    def joins(self, ref):
        """The pairs of nets that a part joins for the main current."""
        pins, kind = self.pins(ref), self.kind(ref)
        if kind == 'panel':
            return [(pins['PV+'], pins['PV-'])]
        if kind == 'mains':
            return [(pins['L'], pins['N'])]
        if kind == 'transformer':
            return [(pins['PV'], pins['SW']), (pins['SA'], pins['SR']), (pins['PV'], pins['SA'])]
        if kind == 'choke':
            return [(pins['A1'], pins['A2']), (pins['B1'], pins['B2'])]
        if kind in ('fet-low', 'fet-high', 'diode', 'coil', 'relay') or kind == 'fuse' and self.parts[ref]['type'] != 'chip-fuse':
            return [self.ends(ref)]
        if kind == 'res' and self.parts[ref]['type'] == 'shunt':
            return [self.ends(ref)]
        return []

    def _power(self):
        """The nets that the main current can reach from the panel and from the mains."""
        riding = {name for name, net in self.nets.items() if net['kind'] == 'riding'}
        found = {'PV', 'PGND', 'L', 'N'}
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
        found = {'PV', 'PGND'}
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
        if net in ends and circuit.figure(ref, 'ohms', 99.0) <= 1.0:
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
        start = math.exp(-forward / 0.02844)
        text = f'D(IS={start:.6g} N=1.1 RS=0 CJO={farads:.6g} VJ=1.3 M=0.5 TT={recovery:.6g})'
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
        out.append('.model switch SW(VT=0.5 VH=-0.45 RON=0.0001 ROFF=50Meg)')
        out += [f'.model {name} {text}' for text, name in self.models.items()]
        out.append(f'.options method=gear maxord=2 reltol=2e-3 abstol=1e-7 vntol=1e-4 chgtol=1e-12 itl4=60 {options}')
        out.append('.save all')
        out.append(f'.tran {step:.6g} {stop:.9g} {record:.9g} {longest or step:.6g} uic')
        out.append('.end')
        return '\n'.join(out) + '\n'


def varistor(circuit, ref):
    """The knee, the steepness and the series resistance of a varistor, from its voltage at 1 mA and its clamping point."""
    part, kind = circuit.parts[ref], circuit.types[circuit.parts[ref]['type']]
    model = kind.get('model', {})
    knee = si(model['knee']) if 'knee' in model else 1.6 * float(re.match(r'[\d.]+', part.get('value', '150'))[0])
    clamp, amps = (si(model['clamp']), si(model['clamp_amps'])) if 'clamp' in model else (knee * 1.646, 50.0)
    steep = math.log(amps / 1e-3) / math.log(clamp / knee)
    # At high current its grains count as a resistor. The figures past the clamping point give it, if the sheet has them.
    ohms = 0.1
    for name, at in (('clamp_500A', 500.0), ('clamp_1000A', 1000.0), ('clamp_100A', 100.0)):
        if name in model:
            ohms = max(0.0, (si(model[name]) - clamp * (at / amps) ** (1 / steep)) / at)
            break
    farads = si(model['capacitance']) if 'capacitance' in model else 600e-12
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
        self.volts = 120.0
        self.hertz = 60.0
        self.angle = 0.0            # of the mains at time 0, as a part of a turn
        self.stop = 1 / 120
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
    zero = {'PGND': '0' if not run.earth else 'pgnd', 'N': 'n'}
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
    terminal = circuit.pins(circuit.of('mains')[0])
    d.line(f'Bmains mains earth V={peak:.9g}*sin({turn:.9g}*time+{2 * math.pi * run.angle:.9g})')
    d.line('Rearth earth 0 0.001')
    plug_l, plug_n = 'plug_l', 'plug_n'
    if run.net == 'lisn':
        # The network that a radio-noise test puts between: 50 uH in each line, and 50 ohm to earth behind a capacitor.
        for side, far in ((plug_l, 'mains'), (plug_n, 'earth')):
            d.r('mains', f'{side}m', far, f'{side}_m', 0.05)
            d.l('mains', f'{side}', f'{side}_m', side, 50e-6)
            d.c('mains', f'{side}x', side, f'{side}_50', 0.1e-6, 0.0)
            d.r('mains', f'{side}x', f'{side}_50', 'earth', 50.0)
    else:
        d.r('mains', 'mains', 'mains', 'mains_l', si(device['mains']['resistance']))
        # A test house keeps the surge out of the mains with a coil of 1.5 mH.
        d.l('mains', 'mains', 'mains_l', plug_l, 1.5e-3 if run.surge else si(device['mains']['inductance']))
        if run.surge:
            # The generator of the combination wave (IEC 61000-4-5), coupled to the line through 18 uF. Run alone in ngspice, it
            # gives 1.5/51 us on an open end and 6.8/17 us into a short, with 2.2 ohm between the two. The standard asks for 1.2/50
            # and 8/20 us within 30 and 20 %, and 2 ohm within 10 %.
            volts, at = run.surge
            d.line(f'Cgen gen_a plug_n 6.04e-6 IC={volts / 0.9242:.6g}')
            d.line(f'Vgen gen_g 0 {pieces([(0, 0), (at, 0), (at + 1e-9, 1)])}')
            d.line('Sgen gen_a gen_b gen_g 0 switch')
            d.line('Rgen1 gen_b plug_n 25.1')
            d.line('Rgen gen_b gen_c 0.941')
            d.line('Lgen gen_c gen_d 10.4e-6 IC=0')
            d.line('Rgen2 gen_d plug_n 19.8')
            d.line(f'Cgenx gen_d {plug_l} 18e-6 IC={-mains_now:.6g}')
        d.r('mains', 'mainsn', 'earth', plug_n, 0.0001)
    if run.pulled is not None:
        d.line(f'Vplug plug 0 {pieces([(0, 1), (run.pulled, 1), (run.pulled + 1e-7, 0)])}')
        d.switch('mains', 'plugl', plug_l, low(terminal['L']), 'plug', 0.0001)
        d.switch('mains', 'plugn', plug_n, node(terminal['N']), 'plug', 0.0001)
        # Somebody's probe on the blades.
        d.r('probe', 'blades', low(terminal['L']), node(terminal['N']), 100e6)
        d.r('probe', 'blade', node(terminal['N']), '0', 100e6)
    else:
        d.r('mains', 'plugl', plug_l, low(terminal['L']), 0.0001)
        d.r('mains', 'plugn', plug_n, node(terminal['N']), 0.0001)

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
        points, t = [(0.0, 0.0)], k * period / stage['phases'] + 1e-8
        while runs and t < min(run.stop, off):
            ask, side = asks(t)
            on = math.sqrt(2 * stage['magnetising'] * ask * top * period / stage['phases']) / panel_volts if side else 0.0
            if on > 3e-8:
                end = min(t + on, off)
                points += [(t, 0), (t + 1e-8, 1), (end + 1e-8, 1), (end + 2e-8, 0)]
            t += period
        d.line(f'V{low(ref)}g {low(ref)}_g 0 {pieces(points)}')
        k += 1

    closures = circuit.of('fet-high')
    for way in (1, -1):
        points, t, last = [(0.0, 0.0)], 0.0, 0
        while t < run.stop:
            on = 1 if runs and t < off and asks(t)[1] == way else 0
            if on != last:
                points += [(t + 1e-9, last), (t + 1e-7, on)]
                last = on
            t += 1e-6
        d.line(f'Vway{"p" if way > 0 else "n"} way{"p" if way > 0 else "n"} 0 {pieces(points)}')
    # Which line each half of the bridge feeds: the one whose filter leads to the live terminal is the first.
    link_net, middle = 'LINK', {}
    for ref in closures:
        drain, source_ = circuit.ends(ref)
        middle.setdefault(source_ if drain == link_net else drain, []).append(ref)
    to_line = [net for net in middle if circuit.series(('coil', 'choke', 'fuse', 'relay'), net, terminal['L']) is not None]

    # The nets inside a row of resistors, such as a bleeder's. Those of the chip's dividers are written further down.
    inside = {name for name, net in circuit.nets.items() if net['kind'] == 'divided'}
    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    chain = {circuit.pins(chip).get(pin) for pin in ('PA0', 'PA4', 'PA6')} - {None} if chip else set()
    sensed = len(chain) + 1
    while chain and len(chain) != sensed:
        sensed = len(chain)
        for ref in circuit.of('res'):
            a, b = circuit.ends(ref)
            chain |= {b} if a in chain and b in inside else {a} if b in chain and a in inside else set()
    inside -= chain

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
            d.line(f'B{name} {node("PGND")} {node("PV")} I={short * run.share:.6g}*(1-exp((v({node("PV")})-{("v(" + node("PGND") + ")") if run.earth else "0"}-{open_})/{bend:.6g}))')
            if run.earth:
                d.c('panel', 'frame', node('PGND'), 'earth', 15e-9, 0.0)
        elif kind == 'cap':
            a, b = (beside(circuit, net, power) for net in circuit.ends(ref))
            if a not in power or b not in power:
                continue
            on_panel = {a, b} <= {'PV', 'PGND'} or any(net in ('PV', 'PGND') for net in (a, b)) and not ({a, b} & {'LINK', 'HRET', 'LF', 'NF'})
            if on_panel and not whole:
                continue
            farads = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'capacitance')
            series = circuit.figure(ref, 'series', 0.02)
            if {a, b} == {'PV', 'PGND'}:
                start = panel_volts if a == 'PV' else -panel_volts
            elif a == 'LINK' or b == 'LINK':
                start = link if a == 'LINK' else -link
            elif on_panel:
                start = 110.0 if b == 'PV' else -110.0
            else:
                start = 0.0 if run.start is not None else mains_now * (1 if circuit.series(('coil', 'choke', 'fuse', 'relay'), a, terminal['L']) is not None else -1)
                if not ({a, b} & {net for net in power if circuit.series(('coil', 'choke', 'fuse', 'relay'), net, terminal['L']) is not None}) or 'PGND' in (a, b):
                    start = 0.0
            d.r(ref, name, node(a), f'{name}_c', max(series, 0.0005))
            d.c(ref, name, f'{name}_c', node(b), farads, start)
        elif kind == 'transformer' and whole:
            lm, ratio = stage['magnetising'], stage['turns']
            figure = lambda key, other: circuit.figure(ref, key, other)
            d.r(ref, f'{name}p', node(pins['PV']), f'{name}_1', figure('primary_ohms', 0.004))
            d.l(ref, f'{name}k', f'{name}_1', f'{name}_2', lm * stage['leak'])
            d.l(ref, f'{name}m', f'{name}_2', node(pins['SW']), lm)
            d.r(ref, f'{name}c', f'{name}_2', node(pins['SW']), figure('core', 3000.0))
            d.r(ref, f'{name}w', node(pins['SA']), f'{name}_w', 10.0)
            d.c(ref, f'{name}w', f'{name}_w', node(pins['SR']), figure('winding', 60e-12))
            # The two windings lie on each other along their length, so half of their capacitance is at each end.
            d.r(ref, f'{name}x', node(pins['PV']), f'{name}_x', 10.0)
            d.c(ref, f'{name}x', f'{name}_x', node(pins['SR']), stage['between'] / 2)
            d.r(ref, f'{name}y', node(pins['SW']), f'{name}_y', 10.0)
            d.c(ref, f'{name}y', f'{name}_y', node(pins['SA']), stage['between'] / 2)
            d.line(f'V{name}i {name}_3 {name}_4 0')
            d.r(ref, f'{name}s', f'{name}_4', node(pins['SA']), figure('secondary_ohms', 0.06))
            d.line(f'E{name} {name}_3 {node(pins["SR"])} {name}_2 {node(pins["SW"])} {-ratio:.9g}')
            d.line(f'F{name} {name}_2 {node(pins["SW"])} V{name}i {-ratio:.9g}')
        elif kind == 'fet-low' and whole:
            d.switch(ref, name, node(pins['D']), node(pins['S']), f'{name}_g', circuit.figure(ref, 'on_hot', 0) or circuit.figure(ref, 'on'))
            d.diode(ref, f'{name}b', node(pins['S']), node(pins['D']), circuit.figure(ref, 'body', 0.9), 0.002, circuit.figure(ref, 'output'), 0.0)
            if run.earth:
                # Its tab, its copper and a soft pad lie against the box, and the box stands at earth.
                d.c(ref, f'{name}box', node(pins['D']), 'earth', 13e-12)
        elif kind == 'fet-high':
            drain, source_ = circuit.ends(ref)
            net = source_ if drain == link_net else drain
            upper = drain == link_net
            way = 'wayp' if (net in to_line) == upper else 'wayn'
            d.switch(ref, name, node(drain), node(source_), way, circuit.figure(ref, 'on_hot', 0) or circuit.figure(ref, 'on'))
            d.diode(ref, f'{name}b', node(source_), node(drain), circuit.figure(ref, 'body', 0.9), 0.02, circuit.figure(ref, 'output'), 0.0)
        elif kind == 'diode':
            a, k_ = circuit.ends(ref)
            if a not in power or k_ not in power or not whole:
                continue
            recovery = circuit.figure(ref, 'recovery', 0.0)
            d.diode(ref, name, node(a), node(k_), circuit.figure(ref, 'forward'), circuit.figure(ref, 'slope', 0.2), circuit.figure(ref, 'junction'), 1e-9 if run.quick and recovery else recovery)
        elif kind == 'coil':
            a, b = circuit.ends(ref)
            henries = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'inductance')
            d.r(ref, name, node(a), f'{name}_l', circuit.figure(ref, 'series'))
            # A core that has given in leaves about the coil's own air.
            d.l(ref, name, f'{name}_l', node(b), henries * (0.15 if run.saturated else 1.0))
            d.r(ref, f'{name}c', f'{name}_l', node(b), circuit.figure(ref, 'core', 10000.0))
        elif kind == 'choke':
            # Two coupled windings. What the mains' current sees is their leakage, and noise to earth sees all of it.
            henries = circuit.figure(ref, 'value') if 'value' in circuit.parts[ref] else circuit.figure(ref, 'inductance')
            leak = circuit.figure(ref, 'leak', 0) or (si(device['filter']['choke_leak']) if 'choke_leak' in device.get('filter', {}) else henries * 0.006)
            series = circuit.figure(ref, 'series')
            for side, start_, end in (('a', pins['A1'], pins['A2']), ('b', pins['B1'], pins['B2'])):
                d.r(ref, f'{name}{side}', node(start_), f'{name}_{side}', series)
                d.l(ref, f'{name}{side}', f'{name}_{side}', node(end), henries)
                d.r(ref, f'{name}{side}c', f'{name}_{side}', node(end), 30000.0)
                d.c(ref, f'{name}{side}', f'{name}_{side}', node(end), circuit.figure(ref, 'winding', 20e-12))
            d.line(f'K{name} L{name}a L{name}b {1 - leak / 2 / henries:.9g}')
        elif kind == 'fuse' and circuit.parts[ref]['type'] != 'chip-fuse':
            a, b = circuit.ends(ref)
            d.r(ref, name, node(a), node(b), circuit.figure(ref, 'series', 0.02))
        elif kind == 'relay':
            a, b = circuit.ends(ref)
            when = run.relays.get(ref, [(0.0, True)])
            if when == 'welded':
                when = [(0.0, True)]
            points = [(0.0, 1.0 if when[0][0] <= 0 and when[0][1] else 0.0)]
            for t, closed in when:
                if t > 0:
                    points += [(t, points[-1][1]), (t + 1e-6, 1.0 if closed else 0.0)]
            d.line(f'V{name}k {name}_k 0 {pieces(points)}')
            d.switch(ref, name, node(a), node(b), f'{name}_k', circuit.figure(ref, 'contact', 0) or circuit.figure(ref, 'contact_ohms', 0.02))
            d.c(ref, name, node(a), node(b), 2e-12)
        elif kind in ('varistor', 'tvs'):
            a, b = circuit.ends(ref)
            if kind == 'varistor':
                knee, steep, ohms, farads = varistor(circuit, ref)
            else:
                knee, clamp, amps = circuit.figure(ref, 'breakdown'), circuit.figure(ref, 'clamp'), circuit.figure(ref, 'clamp_amps')
                steep, ohms, farads = 60.0, max(0.0, (clamp - knee * 1.05) / amps), 100e-12
            d.r(ref, name, node(a), f'{name}_v', max(ohms, 0.001))
            d.line(f'B{name} {name}_v {node(b)} I=1e-3*sgn(v({name}_v,{node(b)}))*min(pow(abs(v({name}_v,{node(b)}))/{knee:.6g},{steep:.6g}),2e7)')
            d.elements.append((ref, 'V', f'{name}_v', node(b), knee, node(a), ohms))
            live = circuit.series(('fuse',), a, terminal['L']) is not None
            d.c(ref, name, f'{name}_v', node(b), farads, (mains_now if live else link if a == link_net else 0.0))
        elif kind == 'res':
            a, b = circuit.ends(ref)
            ohms = circuit.figure(ref, 'ohms', 0.0)
            spans = {a, b} <= power | inside or circuit.parts[ref]['type'] == 'shunt'
            if spans and (whole or not {a, b} & {'PV', 'PGND'}) and ohms:
                d.r(ref, name, node(a), node(b), ohms)

    for ref in circuit.parts:
        if circuit.kind(ref) == 'other' and len({net for net in circuit.pins(ref).values() if net in power}) > 1:
            raise ValueError(f'{ref} is of type {circuit.parts[ref]["type"]}, and no deck has a model of that')

    # The dividers that the chip reads the mains and the link with, on its own ground, and the diodes inside its pins.
    ground, supply = 'gndm', 'm33'
    d.r('tie', 'gndm', ground, node('HRET'), 0.001)
    d.line(f'Vm33 {supply} {ground} 3.3')
    chip = next((ref for ref in circuit.parts if circuit.kind(ref) == 'controller'), None)
    sense = {circuit.pins(chip).get(pin) for pin in ('PA0', 'PA4', 'PA6')} - {None} if chip else set()
    between = set()
    for ref in circuit.of('res'):
        a, b = circuit.ends(ref)
        for one, other in ((a, b), (b, a)):
            if one in sense and circuit.nets.get(other, {}).get('kind') == 'divided':
                between.add(other)
    for ref in circuit.of('res'):
        a, b = circuit.ends(ref)
        if {a, b} & (sense | between) and circuit.figure(ref, 'ohms', 0.0):
            names = {'GNDM': ground, 'M33': supply}
            d.r(ref, low(ref), names.get(a, node(a)), names.get(b, node(b)), circuit.figure(ref, 'ohms'))
    for net in sorted(sense):
        d.line(f'Desd{low(net)}a {ground} {low(net)} esd')
        d.line(f'Desd{low(net)}b {low(net)} {supply} esd')
        d.c('chip', f'pin{low(net)}', low(net), ground, 1e-9)
    if sense:
        d.models['D(IS=1e-14 N=1 RS=20)'] = 'esd'

    if run.stage == 'mean':
        # The stage's average: the power that the control code asks for, into the link.
        angle = f'sin({turn:.9g}*time+{2 * math.pi * run.angle:.9g})'
        live = 1 if runs else 0
        d.line(f'Bstage hret link I={live}*(time<{off:.9g} ? 1 : 0)*min({2 * watts:.6g}*{angle}*{angle}/(max(v(link)-v(hret),1)+1.5),{2 * watts / peak * 1.6:.6g})')
    if run.broken:
        one, other, ohms, at = run.broken
        d.line(f'Vbroken broken 0 {pieces([(0, 0), (at, 0), (at + 1e-6, 1)])}')
        d.switch('broken', 'broken', node(one), node(other), 'broken', ohms)
    # Both sides have to hang on the zero somehow.
    d.r('zero', 'float', 'hret', '0', 100e6)
    if run.earth:
        d.r('zero', 'float2', 'pgnd', '0', 100e6)
    return d
