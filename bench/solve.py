"""Has ngspice solve decks, and reads what it answers. ngspice runs in KiCad's image, with no network."""
import concurrent.futures, os, pathlib, sys
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'tests'))
import spice


class Answer:
    """What ngspice recorded: the time, and each node's voltage and each coil's current by name."""

    def __init__(self, path):
        blob = path.read_bytes()
        cut = blob.index(b'Binary:\n') + len(b'Binary:\n')
        head = blob[:cut].decode(errors='replace').splitlines()
        count = int(next(line for line in head if line.startswith('No. Variables')).split(':')[1])
        points = int(next(line for line in head if line.startswith('No. Points')).split(':')[1])
        at = next(k for k, line in enumerate(head) if line.startswith('Variables:'))
        self.names = {head[at + 1 + k].split()[1].lower(): k for k in range(count)}
        self.data = np.frombuffer(blob, dtype=np.float64, offset=cut, count=count * points).reshape(points, count)
        self.time = self.data[:, 0]

    def v(self, a, b='0'):
        """A node's voltage, from another node."""
        take = lambda n: 0.0 if n == '0' else self.data[:, self.names[f'v({n.lower()})' if f'v({n.lower()})' in self.names else n.lower()]]
        return take(a) - take(b) + np.zeros(len(self.time))

    def i(self, coil):
        for name in (f'i({coil})', f'{coil}#branch'):
            if name in self.names:
                return self.data[:, self.names[name]]
        raise KeyError(coil)

    def mean(self, values, start=0.0):
        t = self.time
        keep = t >= start
        return float(np.trapezoid(values[keep], t[keep]) / (t[keep][-1] - t[keep][0]))


def solve(decks, folder, workers=8):
    """`decks` is name -> text. Gives name -> Answer, or a text that says what went wrong."""
    folder = pathlib.Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    answers = {}

    def one(name):
        path = folder / f'{name}.cir'
        path.write_text(decks[name])
        raw = path.with_suffix('.raw')
        raw.unlink(missing_ok=True)
        _, took, size, said = spice.solve(path)
        if not size:
            return name, f'ngspice gave no answer: {said[:400]}', took
        try:
            answer = Answer(raw)
        except Exception as fault:
            return name, f'its answer cannot be read: {fault}', took
        answer.said = said
        return name, answer, took

    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        for name, answer, took in pool.map(one, decks):
            answers[name] = answer
            if not isinstance(answer, str):
                answer.took = took
    return answers
