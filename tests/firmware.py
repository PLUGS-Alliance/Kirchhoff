#!/usr/bin/env python3
"""Plants faults in the firmware, one at a time, and looks whether the stations refuse them.

    python3 tests/firmware.py TWIN OUT

Each one is a change to the program's source, to how it's built, or to what stands on the board around the chip. The
changed program is built for the chip and runs on the chip's model: first the firmware station, then, if that one finds
nothing, the quick search of the trip station. A fault counts as found if a station fails, or if the build stops. The sound
changes have to pass both stations. The score is 1, less the share of faults missed, less the share of sound ones refused.
"""
import json, pathlib, shutil, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / 'bench'))
import spec

# The design with the specification's rules beside it: the twin reads its limits from the file it is given.
DEVICE = spec.composed_path(ROOT / 'devices' / 'micro-inverter.json')

FAULTS = [
    ('built without any optimisation', [], {'level': '0'}),
    ("the kernel's timer started with its count not cleared", [('kernel.rs', '    SYST_CVR.set(0);\n', '')], {}),
    ('a task started from its address with the lowest bit set', [('kernel.rs', 'tasks[k] as usize as u32 & !1', 'tasks[k] as usize as u32')], {}),
    ('the clock stays at 16 MHz', [('main.rs', 'RCC_CFGR.field(0, 2, 3);\n    while RCC_CFGR.get() >> 2 & 3 != 3 {}', 'RCC_CFGR.field(0, 2, 1);')], {}),
    ('three waits too few for the flash', [('main.rs', 'FLASH_ACR.field(0, 4, FLASH_WAITS);', 'FLASH_ACR.field(0, 4, FLASH_WAITS - 3);'),
                                          ('main.rs', 'while FLASH_ACR.get() & 15 != FLASH_WAITS {}', '')], {}),
    ('the converter at twice the clock that it bears', [('main.rs', 'ADC_CCR.set(3 << 16);', 'ADC_CCR.set(1 << 16);')], {}),
    ('no time for the converter to sample', [], {'device': ('"sampling": ["95 half-cycles"', '"sampling": ["5 half-cycles"')}),
    ('the converter not calibrated', [('main.rs', '        control.set(1 << 28 | 1 << 31);\n        while control.get() >> 31 == 1 {}\n', '')], {}),
    ('the two voltages of the wires swapped', [('main.rs', '1 << 7 | CHANNEL_LINE << 9 | CHANNEL_NEUTRAL << 15', '1 << 7 | CHANNEL_NEUTRAL << 9 | CHANNEL_LINE << 15')], {}),
    ('both switches at the panel on together', [('main.rs', 'Register(TIM2 + CNT).set(TOP / 2);', '')], {}),
    ('the second timer never started', [('main.rs', '    Register(TIM2 + CR1).set(1 << 7 | 1);\n', '')], {}),
    ('a port used before its clock is on', [('main.rs', '    RCC_AHB2ENR.on(1 << 0 | 1 << 1);\n    safe();\n    for pin', '    safe();\n    RCC_AHB2ENR.on(1 << 0 | 1 << 1);\n    for pin')], {}),
    ('the wrong way round in the bridge', [('main.rs', '} else if command.positive {', '} else if !command.positive {')], {}),
    ('a leg’s old switch left on as the new one comes', [('main.rs', '        pins!([], [A_LOW, B_HIGH]);\n        pins!([A_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL], [DISABLE]);', '        pins!([A_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL], [DISABLE]);\n        pins!([], [A_LOW, B_HIGH]);')], {}),
    ('the drivers stay on after a trip', [('main.rs', '    if !command.run {\n        rest(command);', '    if !command.run {')], {}),
    ('a relay that the program never releases', [('main.rs', '        pins!([], [RELAY_NEUTRAL]);\n    }\n}', '    }\n}')], {}),
    ('a crash that leaves the relays closed', [('main.rs', '    pins!([DISABLE], [A_HIGH, A_LOW, B_HIGH, B_LOW, RELAY_LINE, RELAY_NEUTRAL]);', '    pins!([DISABLE], [A_HIGH, A_LOW, B_HIGH, B_LOW]);')], {}),
    ('the two relays swapped', [('main.rs', '    if command.first {\n        pins!([RELAY_LINE], []);\n    } else {\n        pins!([], [RELAY_LINE]);', '    if command.second {\n        pins!([RELAY_LINE], []);\n    } else {\n        pins!([], [RELAY_LINE]);'),
                              ('main.rs', '    if command.second {\n        pins!([RELAY_NEUTRAL], []);', '    if command.first {\n        pins!([RELAY_NEUTRAL], []);')], {}),
    ('the link read in the place of the panel', [('main.rs', 'CHANNEL_PANEL << 21 | CHANNEL_LINK << 27', 'CHANNEL_LINK << 21 | CHANNEL_PANEL << 27')], {}),
    ('no watchdog', [('main.rs', '    IWDG_KR.set(0xCCCC);\n', '')], {}),
    ('a watchdog of half a second', [], {'device': ('"watchdog": ["32 steps"', '"watchdog": ["4000 steps"')}),
    ('nobody watches the crystal', [('main.rs', '    RCC_CR.on(1 << 19);\n', '')], {}),
    ('a crash that leaves the drivers on', [('main.rs', '    RCC_AHB2ENR.on(1 << 0 | 1 << 1);\n    safe();\n    output(DISABLE);', '    RCC_AHB2ENR.on(1 << 0 | 1 << 1);'),
                                           ('main.rs', '    loop {\n        safe();\n    }', '    loop {}')], {}),
    ('the watchdog fed while the control stands still', [('main.rs', 'new.wrapping_sub(ticks) >= TICKS_LEAST && ', ''),
                                                        ('main.rs', '    TICKS.store(TICKS.load(Relaxed).wrapping_add(1), Relaxed);\n', '    TICKS.store(TICKS.load(Relaxed).wrapping_add(1), Relaxed);\n    if TICKS.load(Relaxed) == 6000 {\n        NVIC_ICER0.set(1 << 18);\n    }\n'),
                                                        ('registers.rs', 'pub const NVIC_IPR4', 'pub const NVIC_ICER0: Register = Register(0xE000_E180);\npub const NVIC_IPR4')], {}),
    ('the thermistor not looked at', [('main.rs', 'value <= HOT_STEPS || value >= LOOSE_STEPS', 'false')], {}),
    ('a thermistor that comes off not noticed', [('main.rs', 'value <= HOT_STEPS || value >= LOOSE_STEPS', 'value <= HOT_STEPS')], {}),
    ('an unlocked chip is taken like a locked one', [('main.rs', '    if !locked() {', '    if false {')], {}),
    ('only the debug port is looked at, and not where the chip starts', [('main.rs', '& 0x0C00_00FF == 0x0800_00CC && FLASH_WRP1AR.get() & 0x003F_003F == 0x003F_0000 && FLASH_SEC1R.get() & 1 << 16 != 0', '& 0xFF == 0xCC')], {}),
    ('a debug port that is half shut counts as shut', [('main.rs', 'FLASH_OPTR.get() & 0x0C00_00FF == 0x0800_00CC', 'FLASH_OPTR.get() & 0x0C00_0000 == 0x0800_0000 && FLASH_OPTR.get() & 0xFF != 0xAA')], {}),
    ('the memory protection never turned on', [('main.rs', '    MPU_CTRL.set(1 | 1 << 2);\n', '')], {}),
    ('the lamp winks once too few', [('main.rs', '* 10 + 32768) / 65536', '* 9 + 32768) / 65536')], {}),
    ('the lamp gives heat the number of a damaged program', [('main.rs', 'else if hold != 0 { 5 }', 'else if hold != 0 { 6 }')], {}),
    ('the program not read over', [('main.rs', 'end.read_volatile() } != sum || !kernel::fenced()', 'end.read_volatile() } == 0 || !kernel::fenced()')], {}),
    ('the kernel’s beat above the control interrupt', [('kernel.rs', 'SCB_SHPR3.set(0xE0 << 24 | 0xF0 << 16);', 'SCB_SHPR3.set(0);'),
                                                      ('main.rs', 'NVIC_IPR4.set(0);', 'NVIC_IPR4.set(0xF0 << 16);'),
                                                      ('kernel.rs', '    NOW.store(now().wrapping_add(1), Relaxed);', '    for _ in 0..3000 {\n        unsafe { asm!("nop") };\n    }\n    NOW.store(now().wrapping_add(1), Relaxed);')], {}),
    ('a task that turns interrupts off for 60 us', [('main.rs', '        SEEN.store(kernel::now(), Relaxed);', '        unsafe { asm!("cpsid i") };\n        pause(60 * CYCLES_IN_MICROSECOND);\n        unsafe { asm!("cpsie i") };\n        SEEN.store(kernel::now(), Relaxed);')], {}),
    ('stacks of 24 words', [('kernel.rs', 'pub const WORDS: usize = 128;', 'pub const WORDS: usize = 24;')], {}),
    ('the control’s wait cut to a minute', [('settings', 'wait: 36660,', 'wait: 7332,')], {}),
    ('the readings’ noise cleaned by a filter of 64 ticks', [('main.rs', '    let controller = unsafe', '    static OLD: AtomicU32 = AtomicU32::new(2048 << 8);\n    let old = OLD.load(Relaxed);\n    let new = old - old / 64 + (reading.line as u32) * 4;\n    OLD.store(new, Relaxed);\n    let reading = Reading { line: (new >> 8) as u16, ..reading };\n    let controller = unsafe')], {}),
    ('the current read without its amplifier', [('main.rs', '    OPAMP1_CSR.on(1);\n', '')], {}),
    ('the ticks at 100 us, with the numbers for 50', [('main.rs', 'Register(TIM6 + ARR).set(TICK_CYCLES - 1);', 'Register(TIM6 + ARR).set(2 * TICK_CYCLES - 1);'),
                                                     ('main.rs', '>= TICKS_LEAST &&', '>= TICKS_LEAST / 2 &&')], {}),
    ('a crystal of 8.4 MHz in the place of 8 MHz', [], {'board': ('"crystal": ["8 MHz"', '"crystal": ["8.4 MHz"')}),
]

SOUND = [
    ('built for size', [], {'level': 's'}),
    ('built at the highest level', [], {'level': '3'}),
    ('built at level 1', [], {'level': '1'}),
    ('a watchdog one beat longer', [], {'device': ('"watchdog": ["32 steps"', '"watchdog": ["33 steps"')}),
    ('the watchdog’s clock at its fastest', [], {'board': ('"slow_clock": ["29.5 kHz"', '"slow_clock": ["34 kHz"')}),
    ('a crystal that starts in 5 ms', [], {'board': ('"crystal_starts": ["2 ms"', '"crystal_starts": ["5 ms"')}),
    ('the converter samples twice as long', [], {'device': ('"sampling": ["95 half-cycles"', '"sampling": ["185 half-cycles"')}),
    ('the lamp blinks at another rate', [('main.rs', 'kernel::sleep(100);', 'kernel::sleep(70);')], {}),
    ('the program read over twice as fast', [('main.rs', 'for _ in 0..16 {', 'for _ in 0..32 {')], {}),
    ('one wait more for the flash', [('main.rs', 'FLASH_ACR.field(0, 4, FLASH_WAITS);', 'FLASH_ACR.field(0, 4, FLASH_WAITS + 1);'),
                                    ('main.rs', 'while FLASH_ACR.get() & 15 != FLASH_WAITS {}', '')], {}),
    ('the two timers start in the other order', [('main.rs', '    Register(TIM1 + CR1).set(1 << 7 | 1);\n    Register(TIM2 + CR1).set(1 << 7 | 1);', '    Register(TIM2 + CR1).set(1 << 7 | 1);\n    Register(TIM1 + CR1).set(1 << 7 | 1);')], {}),
    ('the heat looked at by ten readings', [('main.rs', 'if hot >= 5 {', 'if hot >= 10 {')], {}),
]


def change(text, old, new, name):
    if text.count(old) != 1:
        raise SystemExit(f'{name}: the text to change stands there {text.count(old)} times: {old[:60]}')
    return text.replace(old, new)


def trial(twin, out, name, edits, more):
    """Whether the change is refused, and by what."""
    shutil.rmtree(out, ignore_errors=True)
    source, device, board = out / 'changed', out / 'device.json', out / 'board.json'
    shutil.copytree(ROOT / 'firmware' / 'src', source)
    text = DEVICE.read_text()
    if 'device' in more:
        text = change(text, *more['device'], name)
    device.write_text(text)
    # What is there in truth can differ from what the program was made for.
    board.write_text(change(text, *more['board'], name) if 'board' in more else text)
    command = [sys.executable, str(ROOT / 'firmware' / 'build.py'), twin, str(out), '--source', str(source), '--device', str(device),
               '--level', more.get('level', '2')]
    for file, old, new in edits:
        if file == 'settings':
            command += ['--setting', old, new]
        else:
            path = source / file
            path.write_text(change(path.read_text(), old, new, name))
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode:
        if 'error' in done.stderr and 'ASSERT' not in done.stderr:
            raise SystemExit(f'{name}: the changed program does not compile, which shows nothing\n{done.stderr[-2000:]}')
        return 'the build: ' + done.stderr.strip().splitlines()[-1][:120]
    return look(twin, out, 'firmware')


def look(twin, out, station):
    """Whether a station refuses the program in this folder, and why."""
    done = subprocess.run([twin, str(out / 'board.json'), station, str(out / station), str(out)], capture_output=True, text=True)
    if not done.returncode:
        return None
    said = [line.strip() for line in (done.stdout + done.stderr).splitlines() if 'fault:' in line or line.startswith('twin:')]
    return f"{station}: {said[0].replace('fault: ', '') if said else 'it stopped'}"


def main():
    twin, out = str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(sys.argv[2]).resolve()
    only = sys.argv[3] if len(sys.argv) > 3 else ''
    cases, missed, alarms = [], 0, 0
    all = [(faulty, *one) for faulty, group in ((True, FAULTS), (False, SOUND)) for one in group if only in one[0]]
    # The firmware station takes one core, and the trip station takes twelve.
    with ThreadPoolExecutor(10) as several, ThreadPoolExecutor(2) as few:
        first = [several.submit(trial, twin, out / f'trial-{k}', name, edits, more) for k, (_, name, edits, more) in enumerate(all)]
        second = [few.submit(lambda k=k, one=one: one.result() or look(twin, out / f'trial-{k}', 'trip-quick')) for k, one in enumerate(first)]
        for (faulty, name, _, _), one in zip(all, second):
            why = one.result()
            wrong = (why is None) == faulty
            missed += wrong and faulty
            alarms += wrong and not faulty
            cases.append({'name': name, 'faulty': faulty, 'refused': why is not None, 'why': why or ''})
            print(f"{'WRONG' if wrong else 'right'}  {'fault' if faulty else 'sound'}  {name}: {why or 'passed'}", flush=True)
    faults, sound = sum(c['faulty'] for c in cases), sum(not c['faulty'] for c in cases)
    score = max(0, 1 - missed / max(faults, 1) - alarms / max(sound, 1))
    (out / 'firmware-planted.json').write_text(json.dumps(
        {'faulty': faults, 'missed': missed, 'sound': sound, 'false_alarms': alarms, 'score': round(score, 3), 'cases': cases}, indent=1, ensure_ascii=False) + '\n')
    print(f'missed {missed} of {faults} planted faults, refused {alarms} of {sound} sound changes, score {score:.3f}')
    return 1 if missed or alarms else 0


if __name__ == '__main__':
    sys.exit(main())
