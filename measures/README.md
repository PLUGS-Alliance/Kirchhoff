# Neutral measures

33 counts and sizes of a net list, a routed board and a program, for an agent that wants to look at its own work from outside. **None is scored, none is a limit, and less is not better.** A design is judged on what a person, a home or the grid would notice. A second relay adds a part, a net and a loop, and it is there so that a welded contact doesn't leave the plug live.

| What | Measures |
|---|---|
| Net list (11) | parts, nets, pins, pins per net, widest net, kinds of part, loops, flat, jumps, cut, Rent's exponent |
| Board (12) | tracks, length of track, length over the shortest tree, bends, vias, holes, sizes of drill, sides with copper, share under parts, pads per cm², joined pads, narrowest track |
| Program (10) | lines, functions, longest function, decisions, nesting, named states, static values, bytes, longest step, fullest stack |

[`measures.json`](measures.json) holds the words, written once: what each measure means, where its definition is from, what was read of that source, and what it is and isn't known to predict. The program prints them with each answer.

## How to ask

    bazel run //measures/cli:measures_cli -- nets FILE
    bazel run //measures/cli:measures_cli -- board results/micro-inverter/board.jsonl
    bazel run //measures/cli:measures_cli -- code firmware/src/*.rs --measured results/micro-inverter/firmware.json

Each answer has one form: `quantity`, `means`, `at`, `value`, `range`, `unit`, `mark`, `source`, `by`, `says`, `does_not_say`, `definition_from`, and `scored: false`. The mark is K for a count, E for a search or a run that could have missed something, and ? for a figure that isn't known. A figure that isn't known has no value, and `by` says why.

`--row` gives one line with the numbers alone. `nets --table` takes one net list on each line and passes its other fields on, so that the rows can go to `predict`.

## What the sources say

- **Nothing here is known to predict that a circuit works, is safe or can be built.** We found no source that says so, for any of the 33.
- **Pins and parts go with hours of layout.** On 12 boards, a forecast from the pins alone was mostly within 0.47 to 2.09 times, and from the parts within 0.41 to 2.39 times.
- **Counts on code say little about defects.** Over 30 years of one library, lines explained 20 % of the spread in defects and decisions 19.5 %.
- **A board maker's complexity index isn't here.** It has no standard form, and it means something only after one factory has fitted it to 10 or more of its own boards.
- **Rent's exponent is from computers and chips.** The rule bends for small blocks, and all of ours are small. At 35 to 45 parts, nine of our own designs gave exponents from −0.30 to 0.19, six of them below any that the source lists, so under 100 parts the program answers `not known`.

## Does one of them predict anything on our own designs?

    measures predict TABLE.jsonl --outcome FIELD --group FIELD[,FIELD] [--size parts] [--also FIELD]

It compares only items of one group, such as answers to one task, and only pairs whose outcomes differ. The figure is how often the worse of the two has the greater measure: 0.5 is chance. Beside it stand a range (2,000 draws of whole groups), a p-value (2,000 shuffles within groups) and that p after Holm's correction for the number of measures tried. Then the same again among pairs whose size differs by at most 10 %. A measure that only repeats size falls back to 0.5 there.

The outcome can be yes or no, or a number such as repair rounds or seconds. For a number, twice the figure less one is Kendall's tau with the outcome's ties left out.

## How the harder ones are found

| Measure | Way | What the answer is worth |
|---|---|---|
| `flat` | Demoucron, Malgrange and Pertuiset's test on each block | Exact |
| `jumps` | From below: two bounds from Euler's formula. From above: 12 random orders of joining | A range. The value is its upper end |
| `cut` | Kernighan and Lin's swaps from 20 random halves | Never less than the true least |
| `rent` | Halving down to blocks of 4 parts, then a line through the logarithms | An estimate, with two standard errors |
| `longest_step_us`, `stack_used` | Read from a run on the chip's model | The most that was seen. No bound is proved |

A search starts from a seed (`--seed`, 1 if left out), so the same file gives the same answer.

## Tactical calls

- **The graph joins parts to nets.** A net of 12 pins is one point with 12 joins, not 66 joins between parts, so a large ground doesn't look like a tangle.
- **Plates are left out of track lengths,** and a net with a plate is left out of `track_over_tree`, since a plate has no length.
- **Contracts aren't lines.** What `ensures` says in a proved file never runs, so `lines` and `branches` pass over it.
- **`predict` shuffles and draws within groups,** because answers to one task are more like each other than like the rest.

## Tests

`bazel test //measures:measures_test //measures:words_test`. The first holds cases that can be checked by hand: three chips on three nets and five nets each joined to each aren't flat, a ladder, a chain and a grid are, a rectifier has 3 loops, two knots part at the net they share, and an effect that was planted is found where noise isn't. The second checks that every measure has its words and every word its measure.

Checked by hand on 22 December 2026, outside the repository:

- **Against networkx 3.5, on 504 net lists of 11 to 37 parts:** parts, nets, pins, widest net, loops and `flat` were equal on all of them; 391 aren't flat. On 50 of those, `jumps` was equal to networkx's best of 6 greedy orders 45 times, lower 4 times and higher by one once.
- **`predict` on 300 tables with no effect in them:** p fell below 0.05 in 3 to 6 % of them, and the 95 % range held the truth in 93 to 97 %. Each share was equal to a second count in Python.

## Not done yet

- **No tool of the drawing server calls this yet.** An agent has to run the program.
- **One held board can be measured.** `film/second/board.jsonl` and `viewer_build/tests/given/results/board.jsonl` aren't logs of the drawing server: they name devices that they never define, so they can't be replayed.
- **The order of a part's pins isn't used.** So `flat` can be 1 for a circuit that still needs a way across.
- **C is read by its marks, not its grammar.** Functions inside a class, and `if` without braces in `nesting`, are missed.
- **The worst-case time and stack have no proof.** Both are what one run saw.
