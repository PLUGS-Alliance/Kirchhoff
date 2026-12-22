# The assembly cell

What arrives, who it is ordered from, which robot arms could put it together, what happened when one tried in simulation, and how a used device goes to a recovery partner. The device is the micro-inverter that the product designer drew. It is a test case: no device class is settled by it.

Facts are in `worlds/`: `kit.json`, `vendors.json`, `robots.json`, `cell.json`, `partner.json`. Each figure has its mark: K read from a source, E worked out or read second-hand, ? a guess.

## Two halves

| | Language | What it does |
| --- | --- | --- |
| `src/` | Rattle | Every decision: the kit's accounts, the simulated market, the comparison of arms, the judge of the trials, the ways to a partner |
| `run.py`, `board.py`, `show.py` | Python with MuJoCo 4.2.0 (Apache-2.0) | The physics, the search of the shapes and the pictures. They write raw end states and judge nothing |

**Why Python here.** The rule is Rattle everywhere unless there is a critical reason. Contact between solids needs a physics engine, and none is written in Rattle. MuJoCo's own interface is Python. So Python runs the engine, and the Rattle judge reads the file that it writes. `scale/run.py` is the earlier case of the same exception.

## What is computed, what is a formula, what is declared

- **Contact:** the lid, its pedestals, the board's parts, the hard stop, the posts or pins, the screws in their holes and under their heads. The arm's joints have mass, friction and torque limits.
- **Formula:** the vacuum cups' hold and slip, the gasket's pressure and friction, and the thread. The screw goes down 0.7 mm a turn, and its torque is 0.2 x 4 mm x the pull.
- **Declared:** the change of tool, that the screws stand ready in a stand, and that a screw's first turn catches its nut. The gasket is seated in the lid already.
- **Not in it:** the arm touching the table or itself (the plan is refused if a joint comes under 60 mm), cameras, soft cables, and the board, connector and wire steps.

The arm follows a written plan with force feedback. It is not a learned policy, and a pass here is not a robot succeeding in a workshop.

## Faults of the plan itself, found and mended

A failed trial is first checked for a fault of this cell, before the arm or the design gets the blame. Three were found on 21 December 2026, and every trial that they touched was run again.

- **The start posture was drawn at random.** Some trials began 953 mm from the lid. Now one posture for each arm follows the whole plan first.
- **The push on a screw rose and never fell.** It passed the 12 N of `worlds/cell.json`, up to about 23 N on YAM, and pinned the tip. Now it is held at 12 N, down and back up.
- **A screw was gripped while the arm still moved.** On YAM it sat 1.5 mm off the nose's axis. Now the arm settles to 0.1 mm before it grips and before it lowers.

The last two only touch the screws. The lid's trials do not use them, and a sample that was run again gave the same end states.

## Run it

```bash
bazel test //cell:cell_test
```

```bash
bazel-bin/cell/cell kit . results/micro-inverter results/cell
```

```bash
bazel-bin/cell/cell ask . /tmp/market.jsonl 7 catalogue '{"item": "lid"}'
```

`cell` with no arguments lists its commands. `cell market . LOG SEED` serves the ordering interface as MCP tools over standard input and output. Nothing in it reaches a real seller.

The trials need a Python that has MuJoCo. `run.py reach ARM OUT` comes first, then `run.py trials OUT ARMS WAYS MMS N lid|full JOBS`, then `cell judge . OUT FILE...`. A lid trial takes about 2 to 5 seconds of one core and a full one about 90.

## How the judge finds a cause

The same arm, with the same error, tries the lid with no guide, with posts in the nest and with pins in the rim. One that another guide cures is the design's or the nest's. One that no guide cures, and that another arm does not have in the same case, is the arm's. One that neither cures is the arm's or the cell's. A failure at no error at all is the design's, if no other arm passes it. Judge all the files of one kind together, or a cure goes unseen. Each planted fault has to fail: no vacuum, a screw 1.25 times too fat, and in the tests of the judge a loose, crossed, shallow and proud screw.
