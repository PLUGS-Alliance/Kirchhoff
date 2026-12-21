#!/usr/bin/env python3
"""The papers that go with the device, and a drawing of its box, made from the device file and the last run.

    python3 papers/build.py DEVICE.json RESULTS_DIR [--check]

It writes box.svg, label.svg, declaration.md and guide.md to RESULTS_DIR/papers, and box.json with the box's figures. With --check it
writes nothing and says whether the papers there are those that it would write. Nothing here is typed in twice: a limit comes from the
device file, with the source that stands beside it there, and a measured figure from the run. What only a maker can fill in is left as a
blank line, and box.json counts the blanks.
"""
import json, math, pathlib, re, sys
from html import escape

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'materials'))
sys.path.insert(0, str(ROOT / 'bench'))
import spec
from check import amount

INK, LINE, SOFT = '#1c2b2a', '#31504d', '#8aa19e'
BLANK = '______________'


def figure(entry):
    """The number in front of a unit."""
    return float(re.match(r'-?[\d.]+', entry[0]).group())


def read(device_at, results):
    device = spec.composed_data(json.loads(device_at.read_text()))
    calls = [json.loads(line) for line in (results / 'board.jsonl').read_text().splitlines()]
    size = next(c['args'] for c in calls if c['tool'] == 'new_board')
    places = {c['args']['part']: c['args'] for c in calls if c['tool'] == 'place_part'}
    release = json.loads((results / 'release.json').read_text())
    materials = json.loads((results / 'materials.json').read_text())
    return device, size, places, release, materials


def pins(device, ref):
    return len(device['types'][device['parts'][ref]['type']]['pins'])


def box(device, size, materials):
    """The box's own sums: its sizes, its earth, and what stands between a finger and the mains."""
    case, shell = device['case'], device['box']
    inside = materials['measured']['inside_mm']
    wall, rim = amount(shell['wall']), amount(case['flange'])
    outer = [inside[0] + 2 * (wall + rim), inside[1] + 2 * (wall + rim), inside[2] + 2 * wall]
    screws = int(figure(case['screws']))
    around = 2 * (outer[0] - rim + outer[1] - rim)
    # A wire inside comes off and touches the box, before the fuse. The breaker in the house has to open at once.
    cord = figure(case['cord']) * figure(case['cord_wire']) / 1000
    loop = 2 * figure(case['house_wire']) / 1000 + 2 * cord + figure(case['bond']) / 1000
    amps = figure(device['rating']['voltage']) / loop
    trips = figure(case['breaker']) * figure(case['breaker_trips']) / 100
    metal = sum(row['grams'] for row in materials['rows'] if row['place'] == 'box' and row['stuff'] == 'aluminium')
    return {
        'outside_mm': [round(d, 1) for d in outer], 'screws': screws, 'between_screws_mm': round(around / screws), 'earth_fault_A': round(amps),
        'breaker_opens_at_A': round(trips), 'box_at_V_in_that_fault': round(amps * (figure(case['bond']) / 1000 + cord + figure(case['house_wire']) / 1000)),
        'recycled_g': round(metal * figure(case['recycled']) / 100), 'recycled_share': round(metal * figure(case['recycled']) / 100 / materials['mass'], 3),
    }


def holes(outer, rim, screws):
    """Where the screws stand: one at each corner of the rim, and the rest along the long sides."""
    w, h = outer[0], outer[1]
    side = (screws - 4) // 2
    across = [rim / 2 + (w - rim) * k / (side + 1) for k in range(side + 2)]
    return [(x, y) for y in (rim / 2, h - rim / 2) for x in across]


def drawing(device, size, places, found):
    """The box from above with the lid off, and cut through its length."""
    case, shell = device['case'], device['box']
    w, h, deep = found['outside_mm']
    wall, rim, side = amount(shell['wall']), amount(case['flange']), amount(shell['side'])
    off = rim + wall + side
    s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-30 -24 {w + 60:.0f} {h + deep + 100:.0f}" font-family="Atkinson Hyperlegible Next, sans-serif" font-size="6" fill="{INK}">',
         f'<rect x="-30" y="-24" width="{w + 60:.0f}" height="{h + deep + 100:.0f}" fill="#fff"/>',
         f'<g fill="none" stroke="{LINE}" stroke-width=".7">', f'<rect width="{w}" height="{h}" rx="4"/>',
         f'<rect x="{rim}" y="{rim}" width="{w - 2 * rim}" height="{h - 2 * rim}"/>', f'<rect x="{rim + wall}" y="{rim + wall}" width="{w - 2 * rim - 2 * wall}" height="{h - 2 * rim - 2 * wall}"/>',
         f'<rect x="{off}" y="{off}" width="{size["width"]}" height="{size["height"]}" stroke-dasharray="3 2"/>']
    s += [f'<circle cx="{x:.1f}" cy="{y:.1f}" r="2"/>' for x, y in holes(found['outside_mm'], rim, found['screws'])]
    s.append('</g>')
    for ref, why in {**case['wears'], 'J1': '', 'J2': '', 'J3': ''}.items():
        at = places[ref]
        body = [amount(v) for v in device['lands'][device['types'][device['parts'][ref]['type']]['land']]['body']]
        turn = int(at.get('turn', 0)) % 360
        c, n = round(math.cos(math.radians(turn))), round(math.sin(math.radians(turn)))
        corners = [(x * c - y * n, x * n + y * c) for x, y in ((body[0], body[1]), (body[2], body[3]))]
        x0, x1 = sorted(p[0] for p in corners)
        y0, y1 = sorted(p[1] for p in corners)
        s.append(f'<rect x="{off + at["x"] + x0:.1f}" y="{off + at["y"] + y0:.1f}" width="{x1 - x0:.1f}" height="{y1 - y0:.1f}" fill="{"#f3d9b8" if why else "#dfe9e7"}" stroke="{LINE}" stroke-width=".4"/>')
        s.append(f'<text x="{off + at["x"] + (x0 + x1) / 2:.1f}" y="{off + at["y"] + (y0 + y1) / 2 + 2:.1f}" text-anchor="middle">{ref}</text>')
    # The earth stud beside the cord, on the rim.
    s += [f'<circle cx="{w - rim / 2:.1f}" cy="{h * .4:.1f}" r="3" fill="#fff" stroke="{LINE}" stroke-width=".7"/>', f'<text x="{w + 2}" y="{h * .4 + 2:.1f}">earth</text>',
          f'<text x="0" y="-12" font-size="8">From above, with the lid off. Millimetres.</text>', f'<text x="{w / 2:.0f}" y="-3" text-anchor="middle">{w:.0f}</text>',
          f'<text x="-4" y="{h / 2:.0f}" text-anchor="end">{h:.0f}</text>']
    y = h + 34
    s += [f'<text x="0" y="{y - 10}" font-size="8">Cut through its length</text>', f'<g fill="#c9d6d4" stroke="{LINE}" stroke-width=".6">',
          f'<path d="M0 {y + wall} V{y} H{w} V{y + wall} Z"/>', f'<path d="M{rim} {y + wall} V{y + deep} H{w - rim} V{y + wall} H{w} V{y + 2 * wall} H{w - rim - wall} V{y + deep - wall} H{rim + wall} V{y + 2 * wall} H0 V{y + wall} Z"/>', '</g>',
          f'<rect x="{off}" y="{y + deep - wall - amount(shell["below"]) - amount(shell["board"]):.1f}" width="{size["width"]}" height="{amount(shell["board"])}" fill="{LINE}"/>',
          f'<text x="-4" y="{y + deep / 2:.0f}" text-anchor="end">{deep:.0f}</text>', f'<text x="{w / 2:.0f}" y="{y + 18}" text-anchor="middle">the lid, with blocks that press the board down</text>',
          f'<text x="0" y="{y + deep + 12}" fill="{LINE}">{found["screws"]} screws M4, one 3 mm key, and a loose ring of foam.</text>',
          f'<text x="0" y="{y + deep + 21}" fill="{LINE}">The parts in orange wear. Their joints are on the back of the board.</text>', '</svg>']
    return '\n'.join(s) + '\n'


def label(device, release, found):
    rating, rules = device['rating'], device['rules']
    lines = [device['name'], f'Out: {rating["voltage"][0]} ~ {rating["frequency"][0]}, {rating["power"][0]}, {rating["most_current"][0]} at most, power factor 1',
             f'In: one solar panel, {device["panel"]["open_voltage"][0]} open, {device["panel"]["short_current"][0]} short', f'Settings: BC Hydro DGTIR-100, locked. Off in {rules["island"][0]} without the grid',
             f'Program {release["sha256"][:16]}', f'Serial {BLANK}   Made {BLANK}', f'Security fixes until {BLANK}',
             'Not certified. Not tested by any laboratory.', 'Mains voltage inside. Unplug both ends and wait five minutes.']
    s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 70" font-family="Atkinson Hyperlegible Next, sans-serif" font-size="4" fill="{INK}">', f'<rect x=".5" y=".5" width="119" height="69" rx="3" fill="#fff" stroke="{LINE}"/>']
    for k, line in enumerate(lines):
        bold = ' font-size="6" font-weight="700"' if k == 0 else ''
        s.append(f'<text x="5" y="{9 + 7 * k}"{bold}>{escape(line)}</text>')
    return '\n'.join(s + ['</svg>']) + '\n'


LIMITS = [('Stops when the grid goes', 'island', 'within'), ('Stops over', 'most_voltage', ''), ('   in', 'far_time', 'at most'), ('Stops over', 'high_voltage', ''), ('Stops under', 'low_voltage', ''), ('   in', 'near_time', 'at most'),
          ('Stops under', 'least_voltage', ''), ('Stops under', 'low_frequency', ''), ('Stops over', 'high_frequency', ''), ('Waits before it comes back', 'wait', 'at least'), ('Then climbs to full power over', 'ramp', ''),
          ('Stops when the voltage jumps past', 'jump_voltage', ''), ('   in', 'jump_time', 'at most'), ('Distortion of the current', 'distortion', 'at most'), ('Direct current', 'direct', 'at most, of the rated current')]


def sourced(device, entry):
    """A source as the device file gives it, with its short name spelt out."""
    key, _, where = entry[2].partition(',')
    name = device['sources'].get(key, '')
    return (name.split(',')[0] + (', ' + name.split(',')[1].strip() if name.count(',') else '') + (',' + where if where else '')) if name and key not in ('design', 'typical') else entry[2]


def declaration(device, release, materials, found):
    rating, rules = device['rating'], device['rules']
    rows = [f'| {name.strip() if not name.startswith(" ") else "… in"} | {(word + " ") if word and not word.startswith("at most, of") else ""}{rules[key][0]}{" of the rated current" if "rated" in word else ""} | {sourced(device, rules[key])} | {rules[key][1]} |' for name, key, word in LIMITS]
    return f'''# What this inverter is

**This is a design on paper. Nobody has built it, no laboratory has tested it, and it has no certificate.** This page is made from the device file and the last run by `papers/build.py`, so it can't say anything else than they do.

| | |
|---|---|
| Model | {device["name"]} |
| Into the house | {rating["power"][0]} at {rating["voltage"][0]} and {rating["frequency"][0]}. Never more than {rating["most_current"][0]}, also with a program that has forgotten its limits |
| From the panel | One panel: {device["panel"]["open_voltage"][0]} open, {device["panel"]["short_current"][0]} short |
| Program | SHA-256 `{release["sha256"]}`, {release["bytes"]} bytes |
| Settings | BC Hydro's, and no others. They are built into the program and locked in the factory. A unit for another province holds another program, with another hash |
| Serial number, date, maker | {BLANK} |

## The limits that it keeps

K: read in the source. E: second-hand or an estimate.

| What | Limit | From | |
|---|---|---|---|
{chr(10).join(rows)}

## Why it has no update

It has no radio, no port and no account, so nobody can reach it from outside. Its chip is locked in the factory: the debug port is shut for good, and no page of the program can be written. A certificate is for one program, and an update would end it. If a fault in the program is found, the unit is swapped.

- Security fixes, as a free swap, until: {BLANK}
- To report a weakness: {BLANK}. An answer comes within {BLANK} days.
- At its end, send it back to: {BLANK}

## What it's made of

{materials["mass"]:.0f} g, and {materials["stream"]["share"]:.0%} of it has a place to go. The box is bought with {device["case"]["recycled"][0]} recycled metal, on the mill's certificate: {found["recycled_g"]} g, or {found["recycled_share"]:.0%} of the whole.
'''


def guide(device, found):
    case, rows = device['case'], []
    for ref, why in case['wears'].items():
        kind = device['types'][device['parts'][ref]['type']]
        rows.append(f'| {ref} | {kind["maker"]} {kind["part"]}, {device["parts"][ref]["value"]} | {why} | {pins(device, ref)} | {4 + pins(device, ref)} |')
    return f'''# Opening and mending it

**Mains voltage inside, on the capacitors and on the four holes of J3 too.** Unplug it from the wall, then take the panel off, and wait five minutes. Measure C1 to C4 and the link before you touch anything.

## What the lamp says

| Lamp | Means |
|---|---|
| Slow, even blinks | It waits. After a cut that's five minutes |
| Lit, with short winks and a pause | It feeds the house. Each wink is a tenth of {device["rating"]["power"][0]} |
| 1, 2 or 3 flashes and a pause | A relay's contact has welded: the line's, the neutral's, or both. Change K1, K2 or both |
| 4 | A contact doesn't close |
| 5 | Too hot. It goes on by itself when it's cooler |
| 6 | The program is damaged. Swap the unit |
| 7 | The chip was never locked in the factory. Swap the unit |
| Dark | No sun, or F1 or F2 has melted |

## The way in

1. Undo {found["screws"]} screws with a 3 mm key. They go back into the same threads.
2. Lift the lid. Its blocks let go of the parts, for nothing is glued.
3. Undo the four wires at J1 and J2.
4. Lift the board out. It lies on soft pads.
5. Unsolder the part from the back, one pin at a time.

## The parts that wear

| Part | What to buy | Why it goes | Joints | Steps in all |
|---|---|---|---|---|
{chr(10).join(rows)}

A soldering iron, solder wick, a 3 mm key, a small screwdriver and a meter are enough. Each part is a catalogue part, and none is paired with the program.

## Closing it

Lay the ring of foam back in the rim, and turn each screw until the lid touches. Then measure from the plug's earth pin to the box: {case["bond"][0]} at most. If it's more, don't plug it in.
'''


def main():
    words = [w for w in sys.argv[1:] if not w.startswith('--')]
    device_at, results = pathlib.Path(words[0]), pathlib.Path(words[1])
    device, size, places, release, materials = read(device_at, results)
    found = box(device, size, materials)
    papers = {'box.svg': drawing(device, size, places, found), 'label.svg': label(device, release, found), 'declaration.md': declaration(device, release, materials, found), 'guide.md': guide(device, found)}
    found['blanks_for_a_maker'] = sum(text.count(BLANK) for name, text in papers.items() if name.endswith('.md'))
    papers['box.json'] = json.dumps(found, indent=1) + '\n'
    if found['earth_fault_A'] < found['breaker_opens_at_A']:
        raise SystemExit(f'a wire on the box drives {found["earth_fault_A"]} A, and the breaker opens at once only from {found["breaker_opens_at_A"]} A')
    if found['between_screws_mm'] > 120:
        raise SystemExit(f'{found["between_screws_mm"]} mm between two screws is too far for the ring of foam')
    folder = results / 'papers'
    if '--check' in sys.argv:
        stale = [name for name, text in papers.items() if not (folder / name).exists() or (folder / name).read_text() != text]
        raise SystemExit(f'out of step: {", ".join(stale)}' if stale else 0)
    folder.mkdir(exist_ok=True)
    for name, text in papers.items():
        (folder / name).write_text(text)
    print(json.dumps(found))


if __name__ == '__main__':
    main()
