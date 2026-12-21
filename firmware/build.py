#!/usr/bin/env python3
"""Builds the firmware for the chip, from the proved control code and the device file.

    python3 firmware/build.py TWIN OUT [--source FOLDER] [--control FOLDER] [--level 2] [--device FILE]

TWIN is the built program of the twin. It writes `settings.rs` from the device file. The control code is the Rattle
crate `control`. Rattle has no backend for this chip yet, so this script leaves out the contracts, and Rust's compiler
turns the rest into Thumb code. Rattle proves the code, and nobody proves this step: the firmware station runs both
compilers' versions side by side, at every tick.

It needs Rust with its component `rust-src`, and nothing from the network. OUT gets `firmware.bin`, `symbols.json` and
`release.json`: the image's SHA-256, what it was built from, and each piece of software in it. The same sources and the same
compiler give the same image, byte for byte. `release.py` checks that.
"""
import argparse, hashlib, json, os, pathlib, re, shutil, struct, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
TARGET = 'thumbv7em-none-eabi'
FLASH = 0x0800_0000


def leave_out_contracts(text):
    """The same code as Rust: without the clauses between a signature and its body, and without Rattle's own marks."""
    lines, kept, depth = text.split('\n'), [], 0
    for line in lines:
        if depth == 0 and re.match(r'\s+(requires|ensures)\b', line):
            depth = line.count('{') - line.count('}')
            if depth < 0:
                raise SystemExit(f'a contract that this script cannot follow: {line}')
            continue
        if depth:
            depth += line.count('{') - line.count('}')
            continue
        if re.match(r'\s*#\[(partial|total|derive\(Drop\))\]\s*$', line):
            continue
        kept.append(line)
    made = '\n'.join(kept)
    for word in ('ensures', 'requires', 'specs.', 'ghost', 'prove!', '≡'):
        if re.search(re.escape(word), re.sub(r'//.*', '', made)):
            raise SystemExit(f'the control code still holds `{word}` after its contracts were left out')
    return made


def run(command, **more):
    done = subprocess.run(command, capture_output=True, text=True, **more)
    if done.returncode:
        raise SystemExit(f"{' '.join(map(str, command))[:200]}\n{done.stderr[-4000:]}")
    return done.stdout


def library(rustc, host, folder):
    """Rust's core and its helper routines, for the chip. They're built once for each version of Rust."""
    root = pathlib.Path(run([rustc, '--print', 'sysroot']).strip())
    source = root / 'lib/rustlib/src/rust/library'
    if not source.is_dir():
        raise SystemExit('Rust is here without its source. `rustup component add rust-src` adds it.')
    place = folder / 'lib/rustlib' / TARGET / 'lib'
    if not (place / 'done').exists():
        shutil.rmtree(folder, ignore_errors=True)
        place.mkdir(parents=True)
        helpers = source / 'compiler-builtins/compiler-builtins'
        common = [rustc, '--edition', '2024', '--crate-type', 'rlib', '--target', TARGET, '-C', 'opt-level=2', '-C',
                  'panic=abort', '-A', 'warnings', '--out-dir', place]
        env = dict(os.environ, RUSTC_BOOTSTRAP='1', CARGO_MANIFEST_DIR=str(helpers))
        run([*common, '--crate-name', 'core', source / 'core/src/lib.rs'], env=env)
        features = [part for name in ('compiler-builtins', 'unmangled-names', 'mem', 'arch') for part in ('--cfg', f'feature="{name}"')]
        run([*common, '-C', 'codegen-units=16', '--crate-name', 'compiler_builtins', *features, '--cfg', 'thumb', '--cfg',
             'thumb_2', '--sysroot', folder, helpers / 'src/lib.rs'], env=env)
        (place / 'done').write_text('')
    return root / 'lib/rustlib' / host / 'bin/rust-lld'


def total(image):
    """The sum that the program works out over itself, word by word."""
    value = 0xFFFF_FFFF
    for word, in struct.iter_unpack('<I', image):
        value = ((value << 5 | value >> 27) & 0xFFFF_FFFF) ^ word
        value = value * 0x9E37_79B1 & 0xFFFF_FFFF
    return value


def read_elf(data):
    """The bytes for the flash, and where each name is."""
    start, sections = struct.unpack_from('<I', data, 28)[0], struct.unpack_from('<I', data, 32)[0]
    segments, count = struct.unpack_from('<H', data, 44)[0], struct.unpack_from('<H', data, 48)[0]
    image = bytearray()
    for k in range(segments):
        kind, offset, _, place, size, *_ = struct.unpack_from('<8I', data, start + 32 * k)
        if kind == 1 and size:
            at = place - FLASH
            image.extend(b'\xff' * (at + size - len(image)))
            image[at:at + size] = data[offset:offset + size]
    table = [struct.unpack_from('<10I', data, sections + 40 * k) for k in range(count)]
    names = {}
    for _, kind, _, _, offset, size, link, *_ in table:
        if kind == 2:
            texts = table[link][4]
            for at in range(offset, offset + size, 16):
                name, value, length, info, _, _ = struct.unpack_from('<IIIBBH', data, at)
                end = data.index(b'\0', texts + name)
                text = data[texts + name:end].decode()
                if text and not text.startswith('$'):
                    names[text] = [value, length]
    return image, names


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument('twin')
    ask.add_argument('out')
    ask.add_argument('--source', default=HERE / 'src')
    ask.add_argument('--control', default=HERE.parent / 'control/src')
    ask.add_argument('--device', default=HERE.parent / 'devices/micro-inverter.json')
    ask.add_argument('--level', default='2')
    ask.add_argument('--setting', nargs=2, action='append', default=[], help='a text in settings.rs and what to put there, to plant a fault')
    ask.add_argument('--cache', default=HERE.parent / 'out/rust-for-the-chip')
    given = ask.parse_args()
    out = pathlib.Path(given.out).resolve()
    work = out / 'source'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    for file in sorted(pathlib.Path(given.source).glob('*.rs')):
        shutil.copy(file, work / file.name)
    for name in ('guard', 'jump', 'relay', 'track', 'wave'):
        (work / f'{name}.rs').write_text(leave_out_contracts((pathlib.Path(given.control) / f'{name}.rt').read_text()))
    # The twin reads the limits from the file it is given, so it gets the design with the specification's rules beside it.
    sys.path.insert(0, str(HERE.parent / 'bench'))
    import spec
    device = spec.composed_path(given.device, out)
    run([str(pathlib.Path(given.twin).resolve()), str(device), 'firmware-settings', str(work)])

    for old, new in given.setting:
        path = work / 'settings.rs'
        if path.read_text().count(old) != 1:
            raise SystemExit(f'settings.rs does not hold this once: {old}')
        path.write_text(path.read_text().replace(old, new))

    rustc = shutil.which('rustc')
    if not rustc:
        raise SystemExit('there is no rustc on the path')
    about = run([rustc, '-vV'])
    host = re.search(r'^host: (.+)$', about, re.M)[1]
    version = re.search(r'^release: (.+)$', about, re.M)[1]
    cache = pathlib.Path(given.cache).resolve() / version
    linker = library(rustc, host, cache)
    elf = out / 'firmware.elf'
    run([rustc, '--edition', '2021', '--crate-name', 'firmware', '--target', TARGET, '-C', f'opt-level={given.level}', '-C',
         'panic=abort', '-C', 'codegen-units=1', '-C', f'linker={linker}', '-C', f'link-arg=-T{HERE / "link.ld"}', '--sysroot',
         cache, '-A', 'dead_code', work / 'main.rs', '-o', elf])
    image, names = read_elf(elf.read_bytes())
    end = names['__image_end'][0] - FLASH
    image.extend(b'\xff' * (end - len(image)))
    if end != len(image):
        raise SystemExit('the image does not end where the linker says')
    image += struct.pack('<I', total(image))
    (out / 'firmware.bin').write_bytes(image)
    (out / 'symbols.json').write_text(json.dumps({name: at for name, (at, _) in sorted(names.items())}, indent=1) + '\n')
    digest = lambda data: hashlib.sha256(data).hexdigest()
    written = sorted(work.glob('*.rs'))
    record = {
        'device': json.loads(pathlib.Path(given.device).read_text())['name'], 'sha256': digest(bytes(image)), 'bytes': len(image),
        'compiler': f'rustc {version}', 'level': given.level, 'sources': {file.name: digest(file.read_bytes()) for file in written},
        'software': [{'name': 'control', 'what': 'the proved control code', 'from': 'control/'}, {'name': 'firmware', 'what': 'the start, the kernel and the tasks', 'from': 'firmware/src/'},
                     {'name': 'core and compiler_builtins', 'what': "Rust's own library", 'from': f'rust-src {version}'}],
    }
    (out / 'release.json').write_text(json.dumps(record, indent=1) + '\n')
    print(f'{len(image)} bytes, by rustc {version} at level {given.level}')


if __name__ == '__main__':
    main()
