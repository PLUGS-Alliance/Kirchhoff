# What the device is asked to do

[`micro-inverter.json`](micro-inverter.json) has each requirement that PLUGS's draft Specification puts on a plug-in micro-inverter, in our own words: 20 hard ones for the class (`H`), the common ones (`C`), and the figure of merit for its end of life (`M12`). Beside them stand the outside standards that the draft leans on. The four parts are Safe, Secure, Connected and Circular.

Each row has a state:

| State | What it means |
|---|---|
| `checked` | A station of the twin has a figure for it. The row names the station and the figure, and the scorecard (`//classspec:scorecard`) looks it up in the run. If the figure is gone, the program stops |
| `designed` | The design does it, and no station shows it |
| `outside` | Nothing on paper can show it. It needs a laboratory, a maker's promise, a utility's answer or a real unit. `how` says what the design already does towards it |
| `open` | Not covered. `to_do` says what is missing |
| `not asked` | It doesn't apply to this device, and the row says why. Having nothing to lose isn't a point earned |

`source.read` says how we know the text: `own text` (read in the standard itself), `secondary` (read in something that quotes it), `not read` (it's sold, or we couldn't open it) or `proposal` (PLUGS's own).

**Designed to a standard never means certified.** Nobody has built or tested this device. EN 303 645 and NIST IR 8425 are about things on a network, and this one has no link, so here they are a yardstick. The same goes for the rules of the European Union.

```
bazel run --disk_cache=$HOME/.cache/kirchhoff-disk-cache //classspec:scorecard -- results/micro-inverter
```
