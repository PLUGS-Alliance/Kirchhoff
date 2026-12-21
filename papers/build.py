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

HERE = pathlib.Path(__file__).resolve().parent


def facts_of(device_at):
    """The papers' words, colours and limits, from papers/<device>.json. The Rattle port in papers_build/ reads the same file."""
    return json.loads((HERE / (pathlib.Path(device_at).stem + '.json')).read_text(encoding='utf-8'))


def fill(text, given):
    """Puts the figures where the text says {device.rating.power.0} or {release.sha256:.16}: a path through `given`, and Python's
    format after the colon."""
    def one(m):
        at = given
        for step in m.group(1).split('.'):
            at = at[int(step)] if isinstance(at, list) else at[step]
        return format(at, m.group(2)) if m.group(2) else str(at)
    return re.sub(r'\{([\w.]+)(?::([^}]*))?\}', one, text)


def figure(entry):
    """The number in front of a unit."""
    return float(re.match(r'-?[\d.]+', entry[0]).group())


def read(device_at, results, facts):
    names = facts['files']
    device = spec.composed_data(json.loads(device_at.read_text()))
    calls = [json.loads(line) for line in (results / names['board_log']).read_text().splitlines()]
    size = next(c['args'] for c in calls if c['tool'] == 'new_board')
    places = {c['args']['part']: c['args'] for c in calls if c['tool'] == 'place_part'}
    release = json.loads((results / names['release']).read_text())
    materials = json.loads((results / names['materials']).read_text())
    return device, size, places, release, materials


def pins(device, ref):
    return len(device['types'][device['parts'][ref]['type']]['pins'])


def box(device, size, materials, facts):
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
    metal = sum(row['grams'] for row in materials['rows'] if row['place'] == facts['metal']['place'] and row['stuff'] == facts['metal']['stuff'])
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


def drawing(device, size, places, found, facts):
    """The box from above with the lid off, and cut through its length."""
    case, shell = device['case'], device['box']
    w, h, deep = found['outside_mm']
    wall, rim, side = amount(shell['wall']), amount(case['flange']), amount(shell['side'])
    off = rim + wall + side
    ink, line, words = facts['colours']['ink'], facts['colours']['line'], facts['drawing']
    paper = facts['colours']['paper']
    s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-30 -24 {w + 60:.0f} {h + deep + 100:.0f}" font-family="{facts["font"]}" font-size="6" fill="{ink}">',
         f'<rect x="-30" y="-24" width="{w + 60:.0f}" height="{h + deep + 100:.0f}" fill="{paper}"/>',
         f'<g fill="none" stroke="{line}" stroke-width=".7">', f'<rect width="{w}" height="{h}" rx="4"/>',
         f'<rect x="{rim}" y="{rim}" width="{w - 2 * rim}" height="{h - 2 * rim}"/>', f'<rect x="{rim + wall}" y="{rim + wall}" width="{w - 2 * rim - 2 * wall}" height="{h - 2 * rim - 2 * wall}"/>',
         f'<rect x="{off}" y="{off}" width="{size["width"]}" height="{size["height"]}" stroke-dasharray="3 2"/>']
    s += [f'<circle cx="{x:.1f}" cy="{y:.1f}" r="2"/>' for x, y in holes(found['outside_mm'], rim, found['screws'])]
    s.append('</g>')
    for ref, why in {**case['wears'], **{ref: '' for ref in facts['beside']['parts']}}.items():
        at = places[ref]
        body = [amount(v) for v in device['lands'][device['types'][device['parts'][ref]['type']]['land']]['body']]
        turn = int(at.get('turn', 0)) % 360
        c, n = round(math.cos(math.radians(turn))), round(math.sin(math.radians(turn)))
        corners = [(x * c - y * n, x * n + y * c) for x, y in ((body[0], body[1]), (body[2], body[3]))]
        x0, x1 = sorted(p[0] for p in corners)
        y0, y1 = sorted(p[1] for p in corners)
        s.append(f'<rect x="{off + at["x"] + x0:.1f}" y="{off + at["y"] + y0:.1f}" width="{x1 - x0:.1f}" height="{y1 - y0:.1f}" fill="{facts["colours"]["wears"] if why else facts["colours"]["part"]}" stroke="{line}" stroke-width=".4"/>')
        s.append(f'<text x="{off + at["x"] + (x0 + x1) / 2:.1f}" y="{off + at["y"] + (y0 + y1) / 2 + 2:.1f}" text-anchor="middle">{ref}</text>')
    # The earth stud beside the cord, on the rim.
    s += [f'<circle cx="{w - rim / 2:.1f}" cy="{h * .4:.1f}" r="3" fill="{paper}" stroke="{line}" stroke-width=".7"/>', f'<text x="{w + 2}" y="{h * .4 + 2:.1f}">{words["earth"]}</text>',
          f'<text x="0" y="-12" font-size="8">{words["above"]}</text>', f'<text x="{w / 2:.0f}" y="-3" text-anchor="middle">{w:.0f}</text>',
          f'<text x="-4" y="{h / 2:.0f}" text-anchor="end">{h:.0f}</text>']
    y = h + 34
    s += [f'<text x="0" y="{y - 10}" font-size="8">{words["cut"]}</text>', f'<g fill="{facts["colours"]["cut"]}" stroke="{line}" stroke-width=".6">',
          f'<path d="M0 {y + wall} V{y} H{w} V{y + wall} Z"/>', f'<path d="M{rim} {y + wall} V{y + deep} H{w - rim} V{y + wall} H{w} V{y + 2 * wall} H{w - rim - wall} V{y + deep - wall} H{rim + wall} V{y + 2 * wall} H0 V{y + wall} Z"/>', '</g>',
          f'<rect x="{off}" y="{y + deep - wall - amount(shell["below"]) - amount(shell["board"]):.1f}" width="{size["width"]}" height="{amount(shell["board"])}" fill="{line}"/>',
          f'<text x="-4" y="{y + deep / 2:.0f}" text-anchor="end">{deep:.0f}</text>', f'<text x="{w / 2:.0f}" y="{y + 18}" text-anchor="middle">{words["lid"]}</text>',
          f'<text x="0" y="{y + deep + 12}" fill="{line}">{fill(words["screws"], {"found": found})}</text>',
          f'<text x="0" y="{y + deep + 21}" fill="{line}">{words["wears"]}</text>', '</svg>']
    return '\n'.join(s) + '\n'


def label(device, release, found, facts):
    given = {'device': device, 'release': release, 'found': found, 'blank': facts['blank']}
    lines = [fill(line, given) for line in facts['label']]
    s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 70" font-family="{facts["font"]}" font-size="4" fill="{facts["colours"]["ink"]}">',
         f'<rect x=".5" y=".5" width="119" height="69" rx="3" fill="{facts["colours"]["paper"]}" stroke="{facts["colours"]["line"]}"/>']
    for k, line in enumerate(lines):
        bold = ' font-size="6" font-weight="700"' if k == 0 else ''
        s.append(f'<text x="5" y="{9 + 7 * k}"{bold}>{escape(line)}</text>')
    return '\n'.join(s + ['</svg>']) + '\n'


def sourced(device, entry, facts):
    """A source as the device file gives it, with its short name spelt out."""
    key, _, where = entry[2].partition(',')
    name = device['sources'].get(key, '')
    return (name.split(',')[0] + (', ' + name.split(',')[1].strip() if name.count(',') else '') + (',' + where if where else '')) if name and key not in facts['unsourced'] else entry[2]


def declaration(device, release, materials, found, facts):
    rules, table = device['rules'], facts['limits']
    rows = [fill(table['row'], {'what': row['what'], 'before': row['before'], 'amount': rules[row['key']][0], 'after': row['after'],
                                'source': sourced(device, rules[row['key']], facts), 'mark': rules[row['key']][1]}) for row in table['rows']]
    given = {'device': device, 'release': release, 'materials': materials, 'found': found, 'blank': facts['blank'], 'rows': '\n'.join(rows)}
    return fill('\n'.join(facts['declaration']), given)


def guide(device, found, facts):
    case, rows, table = device['case'], [], facts['wears']
    for ref, why in case['wears'].items():
        kind = device['types'][device['parts'][ref]['type']]
        rows.append(fill(table['row'], {'ref': ref, 'maker': kind['maker'], 'part': kind['part'], 'value': device['parts'][ref]['value'], 'why': why,
                                        'joints': pins(device, ref), 'steps': table['steps_before'] + pins(device, ref)}))
    given = {'device': device, 'found': found, 'blank': facts['blank'], 'rows': '\n'.join(rows)}
    return fill('\n'.join(facts['guide']), given)


def main():
    words = [w for w in sys.argv[1:] if not w.startswith('--')]
    device_at, results = pathlib.Path(words[0]), pathlib.Path(words[1])
    facts = facts_of(device_at)
    device, size, places, release, materials = read(device_at, results, facts)
    names = facts['files']
    found = box(device, size, materials, facts)
    papers = {names['drawing']: drawing(device, size, places, found, facts), names['label']: label(device, release, found, facts),
              names['declaration']: declaration(device, release, materials, found, facts), names['guide']: guide(device, found, facts)}
    found['blanks_for_a_maker'] = sum(papers[names[k]].count(facts['blank']) for k in ('declaration', 'guide'))
    papers[names['box']] = json.dumps(found, indent=1) + '\n'
    if found['earth_fault_A'] < found['breaker_opens_at_A']:
        raise SystemExit(fill(facts['refused']['earth'], {'found': found}))
    if found['between_screws_mm'] > facts['screws_apart_most_mm']:
        raise SystemExit(fill(facts['refused']['screws'], {'found': found}))
    folder = results / names['folder']
    if '--check' in sys.argv:
        stale = [name for name, text in papers.items() if not (folder / name).exists() or (folder / name).read_text() != text]
        raise SystemExit(f'out of step: {", ".join(stale)}' if stale else 0)
    folder.mkdir(exist_ok=True)
    for name, text in papers.items():
        (folder / name).write_text(text)
    print(json.dumps(found))


if __name__ == '__main__':
    main()
