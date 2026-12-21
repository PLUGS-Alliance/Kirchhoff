"""The Bench's engine as an MCP server over standard input and output, for an agent.

    python3 bench/mcp.py

Its tools read the three inputs from their three places: the design from a file the caller names, the limits from the
pinned specification and a profile, and the stations from `bench/stations.json`. None of them changes the
specification, the stations or a design file: `grade` writes only into the folder it is given.

- `specification`: the revision graded against, whether its files were checked, and the profiles.
- `limits`: every limit of one profile, with the row of the class it comes from.
- `stations`: the test stations, each with its rig and the standard's test, and the design checks.
- `compose`: the design with the profile's limits in it, written where the caller says, as the twin reads it.
- `grade`: one design through the engine (`bench/grade.py`), and its stamped result.

The draw server for one board is a different one: `server/`, started as `kirchhoff FILE.jsonl`.
"""
import io, json, pathlib, sys, contextlib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import grade as engine
import spec as specification

NAME, VERSION = 'kirchhoff-bench', '0.1.0'

TOOLS = [
    {'name': 'specification', 'description': 'The Specification revision that the Bench grades against, how its files were checked, and its profiles.',
     'inputSchema': {'type': 'object', 'properties': {}}},
    {'name': 'limits', 'description': 'Every limit of one profile, in SI units and as written, with the row of the class it comes from.',
     'inputSchema': {'type': 'object', 'properties': {'profile': {'type': 'string', 'description': 'a profile name; the default when left out'}}}},
    {'name': 'stations', 'description': 'The test stations (each with the rig it copies and the standard\'s test) and the design checks.',
     'inputSchema': {'type': 'object', 'properties': {'kind': {'type': 'string', 'enum': ['test station', 'design check']}}}},
    {'name': 'compose', 'description': 'Write a design file with the profile\'s limits in it, as the twin reads it. Returns the path.',
     'inputSchema': {'type': 'object', 'required': ['design', 'out'], 'properties': {'design': {'type': 'string'}, 'out': {'type': 'string'}, 'profile': {'type': 'string'}}}},
    {'name': 'grade', 'description': 'Grade one design (a hand-in or a whole device file) against the pinned specification under one profile. Writes OUT/grade.json and returns the stamped result.',
     'inputSchema': {'type': 'object', 'required': ['design', 'out'], 'properties': {
         'design': {'type': 'string', 'description': 'path of a hand-in or a device file'}, 'out': {'type': 'string', 'description': 'a folder for the result'},
         'profile': {'type': 'string'}, 'reference': {'type': 'string', 'description': 'a reference score.json, for a hand-in'},
         'stations': {'type': 'array', 'items': {'type': 'string'}, 'description': 'the twin\'s stations, for a device file'}}}},
]


def call(name, args):
    if name == 'specification':
        spec = specification.default()
        return {'specification': spec.line(), 'checked': spec.checked, 'limits': spec.limits_name(), 'default': spec.default,
                'profiles': {n: spec.limits['profiles'][n].get('title') for n in spec.order}}
    if name == 'limits':
        spec = specification.default()
        profile, _ = spec.profile(args.get('profile'))
        rows = {**spec.rules(profile), **(spec.limits.get('bench') or {})}
        return {'profile': profile, 'limits': {k: {'si': specification.amount(v), 'as_written': v[0], 'mark': v[1], 'source': v[2], 'row': spec.row(k)} for k, v in sorted(rows.items())}}
    if name == 'stations':
        rows = engine.stations()
        return [s for s in rows if not args.get('kind') or s['kind'] == args['kind']]
    if name == 'compose':
        return {'path': str(specification.compose_file(args['design'], args['out'], args.get('profile')))}
    if name == 'grade':
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            result = engine.grade(args['design'], args['out'], args.get('profile'), args.get('reference'), only=args.get('stations'), tell=lambda line: print(line))
        keep = ('name', 'kind', 'verdict', 'score', 'ranked', 'completeness', 'index', 'failed', 'failed_stations', 'not_run', 'missing_musts', 'figures', 'profile', 'specification', 'checked', 'stamp', 'seconds')
        return {'result': {k: result[k] for k in keep if k in result}, 'written': str(pathlib.Path(args['out']) / 'grade.json'), 'log': said.getvalue()[-4000:]}
    raise KeyError(name)


def answer(message):
    method, ident = message.get('method'), message.get('id')
    if method == 'initialize':
        result = {'protocolVersion': message.get('params', {}).get('protocolVersion', '2025-06-18'), 'capabilities': {'tools': {}},
                  'serverInfo': {'name': NAME, 'version': VERSION}}
    elif method == 'tools/list':
        result = {'tools': TOOLS}
    elif method == 'tools/call':
        params = message.get('params') or {}
        try:
            got = call(params.get('name'), params.get('arguments') or {})
            result = {'content': [{'type': 'text', 'text': json.dumps(got, ensure_ascii=False, indent=1)}], 'isError': False}
        except specification.Refused as why:
            result = {'content': [{'type': 'text', 'text': f'refused: {why}'}], 'isError': True}
        except KeyError as why:
            return {'jsonrpc': '2.0', 'id': ident, 'error': {'code': -32602, 'message': f'no tool {why}'}}
        except Exception as why:
            result = {'content': [{'type': 'text', 'text': f'{type(why).__name__}: {why}'}], 'isError': True}
    elif method == 'ping':
        result = {}
    elif ident is None:
        return None        # a notification
    else:
        return {'jsonrpc': '2.0', 'id': ident, 'error': {'code': -32601, 'message': f'no method {method}'}}
    return {'jsonrpc': '2.0', 'id': ident, 'result': result}


def main():
    for line in sys.stdin:
        if not line.strip():
            continue
        try:
            message = json.loads(line)
        except json.JSONDecodeError as why:
            print(json.dumps({'jsonrpc': '2.0', 'id': None, 'error': {'code': -32700, 'message': str(why)}}), flush=True)
            continue
        reply = answer(message)
        if reply is not None:
            print(json.dumps(reply, ensure_ascii=False), flush=True)


if __name__ == '__main__':
    main()
