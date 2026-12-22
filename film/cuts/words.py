#!/usr/bin/env python3
"""The words of a cut, from its one file: python3 film/cuts/words.py NAME [OUT_FOLDER]

It checks them, and with a folder it writes two files: NAME.srt, the captions for YouTube and X, and NAME-voice.txt, a script
for whoever reads them aloud. It fails when the cut is too long, when a caption leaves too fast to be read, or when a figure
in a caption isn't the one that canada.json gives."""
import json, pathlib, sys

HERE = pathlib.Path(__file__).parent
MOST = 17.0  # characters in a second, the usual top speed of subtitles for adults

def stamp(t):
    ms = round(t * 1000)
    return f'{ms // 3600000:02}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02},{ms % 1000:03}'

def said(cut):
    at = 0
    for c in cut['clips']:
        for s in c.get('say', []):
            to = min(s.get('to', c['seconds']), c['seconds'])
            yield c, at + s['at'], at + to, [s['big']] + ([s['more']] if s.get('more') else [])
        at += c['seconds']

def figures():
    d = json.loads((HERE / 'canada.json').read_text())
    p = {q['short']: q for q in d['provinces']}
    made, sent, ab = d['canada']['generated'], d['sums']['to_provinces'], p['AB']
    assert sum(q.get('to_provinces', 0) for q in p.values()) == sent == sum(q.get('from_provinces', 0) for q in p.values())
    assert abs(sum(q['generated'] for q in p.values()) - made) <= 5
    assert p['NL']['to_provinces'] / sent > 0.5
    return [f"Alberta made {ab['generated'] / 1e6:.1f} TWh in 2025.",
            f"Of every 100 units, {100 * (1 - (ab['to_provinces'] + ab['to_us']) / ab['generated']):.0f} stayed in the province.",
            f"For each 100 units made, about {100 * sent / made:.0f} went to another province."]

def main():
    name, bad = sys.argv[1], 0
    cut = json.loads((HERE / f'{name}.json').read_text())
    long, lines = sum(c['seconds'] for c in cut['clips']), list(said(cut))
    def say(good, what):
        nonlocal bad
        bad += not good
        print('ok  ' if good else 'FAIL', what)
    say(long < cut['most_seconds'], f"{name} is {long:.1f} s of at most {cut['most_seconds']}")
    for c, a, b, w in lines:
        fast = len(' '.join(w)) / (b - a)
        if fast > MOST: say(False, f"{c['id']}: {fast:.1f} characters a second in {b - a:.1f} s: {' '.join(w)}")
    say(True, f'{len(lines)} captions read')
    if any(c.get('draw') == 'country' for c in cut['clips']):
        every = [s for *_, w in lines for s in w]
        for f in figures(): say(f in every, f'canada.json gives: {f}')
    if len(sys.argv) > 2:
        out = pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
        (out / f'{name}.srt').write_text('\n'.join(f"{n}\n{stamp(a)} --> {stamp(b)}\n" + '\n'.join(w) + '\n' for n, (_, a, b, w) in enumerate(lines, 1)))
        (out / f'{name}-voice.txt').write_text(f"{cut['title']}\n{long:.0f} seconds. Each line starts at the time beside it.\n\n" + ''.join(f"{int(a // 60)}:{a % 60:04.1f}  {' '.join(w)}\n" for _, a, _, w in lines))
    sys.exit(bool(bad))

main()
