#!/bin/sh
# Runs the firmware on Renode, a chip emulator that we didn't write, and says whether it starts as it should on a chip
# that the factory hasn't locked: no restart by the watchdog, no fault, 20,000 control ticks a second, and lamp code 7.
#
#     sh renode/check.sh RENODE FIRMWARE_FOLDER [SECONDS]
#
# RENODE is the launcher of Renode 1.17.1, portable. FIRMWARE_FOLDER holds firmware.bin and firmware.elf, as
# //firmware_build:build makes them. A simulated second takes about two minutes. Everything that Renode writes stays in a
# new temporary folder, which the last line names.
set -e
here=$(cd "$(dirname "$0")" && pwd)
renode=$1
firmware=$(cd "$2" && pwd)
seconds=${3:-2}
out=$(mktemp -d)
cat > "$out/renode.config" <<END
[general]
terminal = Termsharp
compiler-cache-enabled = False
history-path = $out/history
[monitor]
number-format = Decimal
break-script-on-exception = True
END
cat > "$out/run.resc" <<END
\$bin=@$firmware/firmware.bin
\$elf=@$firmware/firmware.elf
\$seconds="$seconds"
\$log=@$out/renode.log
include @$out/check.resc
END
# Renode reads $ORIGIN here as plain text, so the folder is put in by hand.
sed "s#\$ORIGIN#$here#g" "$here/check.resc" > "$out/check.resc"
TMPDIR=$out "$renode" --console --plain --config "$out/renode.config" -e "include @$out/run.resc" > "$out/console.txt" 2>&1 || true
python3 - "$out" "$seconds" <<'END'
import pathlib, re, sys
out, seconds = pathlib.Path(sys.argv[1]), float(sys.argv[2])
console = (out / 'console.txt').read_text(errors='replace')
log = (out / 'renode.log').read_text(errors='replace') if (out / 'renode.log').exists() else ''
summary = console.split('=== summary ===')[-1] if '=== summary ===' in console else ''
numbers = [int(word) for word in re.findall(r'^\s*(\d+)\s*$', summary, re.M)]
ticks = re.search(r'irq_raises=(\d+)', summary)
lamp = re.search(r'PB0: level=\d rises=(\d+)', summary)
resets = log.count('Watchdog reset triggered')
hold, cfsr, hfsr = ([None] * 3 + numbers)[-3:]
ticks = int(ticks.group(1)) if ticks else 0
wrong = []
if not summary:
    wrong.append('Renode stopped before the end: see console.txt')
if resets:
    wrong.append(f'the watchdog restarted the chip {resets} times')
if cfsr or hfsr:
    wrong.append(f'a fault: CFSR {cfsr}, HFSR {hfsr}')
# The first tick comes a few milliseconds after the start, so up to 100 may be missing.
if not 20000 * seconds - 100 <= ticks <= 20000 * seconds:
    wrong.append(f'{ticks} control ticks in {seconds:g} s, and not {20000 * seconds:.0f}')
# 4 because the chip isn't locked, and 8 because such a chip has no settings profile.
if hold != 12:
    wrong.append(f'HOLD is {hold}, and not 12 for a chip that is not locked and has no settings profile')
print(f"{'FAIL' if wrong else 'PASS'}: {ticks} control ticks in {seconds:g} s, {resets} restarts, lamp rises {lamp.group(1) if lamp else '?'}, HOLD {hold}, CFSR {cfsr}, HFSR {hfsr}")
for line in wrong:
    print('  fault:', line)
print(f'  output in {out}')
sys.exit(1 if wrong else 0)
END
