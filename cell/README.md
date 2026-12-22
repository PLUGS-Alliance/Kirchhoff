# The assembly cell

What arrives, who it is ordered from, which robot arms could put it together, what happened when one tried in simulation, and how a used device goes to a recovery partner. The device is the micro-inverter that the product designer drew. It is a test case: no device class is settled by it.

It exists in two revisions: A as first drawn, and B drawn again for a robot (`products/micro-inverter-b.json`), which stands beside A and does not replace it. `cell apart .` checks that B's device file differs from A's only where `worlds/kit.json` says so; `//cell:live_test` runs it.

Facts are in `worlds/`: `kit.json`, `vendors.json`, `robots.json`, `cell.json`, `build.json`, `any.json`, `partner.json`. Each robot of round three has a file of its own in [`worlds/robots/`](../worlds/robots/README.md). Each figure has its mark: K read from a source, E worked out or read second-hand, ? a guess.

## Two halves

| | Language | What it does |
| --- | --- | --- |
| `src/` | Rattle | Every decision: the kit's accounts, the simulated market, the comparison of arms, the judge of the trials, the ways to a partner |
| `run.py`, `board.py`, `show.py` | Python with MuJoCo 4.2.0 (Apache-2.0) | Round one: the lid and its screws, the search of the shapes, the pictures. They write raw end states and judge nothing |
| `build.py`, `film.py`, `clash.py` | the same | Round two: the whole build and the teardown of either revision, its films, and how near the arm comes to what stands around it |
| `robot.py`, `hands.py`, `pair.py` | the same | Round three: a robot read from a file, the whole job by one or two hands of any such robot, and revision A's steps that take two hands at once |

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

## Round two: the whole build and the teardown

`build.py` does each step in order with one arm, and starts the teardown from the state in which the build ended. A step that needs a failed one is not attempted, and says which one stopped it.

| | Revision A | Revision B |
| --- | --- | --- |
| Build | find the box, board, six nylon screws, lid, eight screws | find the box, board, two plugs, lid, eight screws |
| Not attempted, and why | connectors, cord, earth, four leads into screw terminals, the lid's bond wire: each takes two hands or a view inside a wall | connectors, cord and earth: a harness shop does them on a bench. That moves the two-handed work, and does not remove it |
| Teardown | screws, lid (its bond wire holds it), a person cuts the wire, lid, board screws, board | screws, lid, two plugs, board |

**New in the physics.** Contact: the board on its bosses or pins, the plugs' noses in their headers, the leads as chains of short stiff links, the lid's pillars on the pins. Formula: the gap pads (they push back when squeezed, stick, and let go when peeled), the cups on the transformers, the foam's own damping. In the solver: a plug's contacts hold it until 16 N push it in or 12 N pull it out.

**Two ways of working.** *Blind*: the arm goes where the drawing says. *Touch*: it first touches the box's rim at three points and moves its plan by what it felt, with 0.05 mm of noise.

**Declared, and so not tested.** The change of tool: the new tool is simply there, and `clash.py` books its first second on a line of its own. That the screws, plugs and lid wait where the plan expects them. That a screw's first turn catches its nut. In the teardown: that the bit turns the screw and that the nose's vacuum lifts it out. No screw is seized, no pad has aged, and no plug has been in for ten years. The sprung foot that holds the header down while a plug is pulled is a force with no shape.

**The pads' gap.** Each trial draws its own gap by its seed, 0.1 mm either way around the 1.000 mm of the drawing. The pad is 1.016 mm. So in some trials the pads touch nothing, every step still passes, and the row says so (`pads_touch`). The judge counts the share from the tolerance itself, 42 of 100, and not from the few gaps that the seeds drew. It is gap 33 in `GAPS.md`.

**The arm's path.** The bare tools and the arm's links have no contact in the physics. `clash.py film` measures afterwards how near they came to the posts, the box, the lid and the parts, for a whole filmed trial.

## What round two found

68 runs, none thrown out, the deepest contact 0.34 mm. Each count is runs that worked, of runs tried.

| Way of working | Revision A | Revision B |
| --- | --- | --- |
| UR5e, touch, 0.5 to 5 mm out | each step that it tries 15 of 15, but the lid comes off 0 of 15 until a person cuts its wire | every step 15 of 15 |
| FR3, touch, 0.5 to 2 mm | the same, 6 of 6 and 0 of 6 | every step 6 of 6 |
| YAM, touch, 0.5 to 2 mm | the board lands 0.7 mm off its place, 6 of 6; the limit is 0.4 | every step 6 of 6 |
| UR5e, blind, 0 mm | the same as with touch, 1 run | every step, 1 run |
| UR5e, blind, 0.5 mm | the board lands 0.6 mm off, 2 of 2 | every step 2 of 2 |
| UR5e, blind, 1 mm | stops at the board screws, 2 of 2 | the build 2 of 2; at teardown the bit misses a socket in 1 of 2 |
| UR5e, blind, 2 mm | stops at the board screws, 2 of 2 | stops at the board, 2 of 2 |

- **The judge is awake:** six runs with a planted fault (no vacuum and a fat screw on both, a weak push and no foot on B) each fail at the step that the fault touches.
- **The figures hold when the sums change:** half the time step (five runs) and wire four times as stiff (two runs) give the same steps. With stiff wire plug J1 stands 0.25 mm out and not 0.01.
- **Few runs.** Two or three seeds for each case show where a step stops. They do not give a rate of failure.

## Faults of round two, found and mended

Every trial that one of these touched was thrown away and run again.

- **The pads were ten times too soft, and the board walked on them.** The formula left out what else pushed on the board. The pads are now solved together, for the board and the lid as whole bodies.
- **Screws stayed in their holes after they were "out".** A body at rest is left out of the sums to save time, and MuJoCo does not wake it when its hold is moved. The board was then thrown down when the cups touched it. Each change of a hold now wakes its body, and a screw counts as out only if it stands in the stand.
- **A plug sprang back 1.2 mm when the gripper let go.** Its grip was a formula outside the solver, one step late. It is now in the solver.
- **The screwdriver went through the posts on its way between places**, by up to 12 mm, and the carried board by 17 mm. Nothing in the physics stopped it. The tools now go over the posts, and each arm's standing place was looked for again on that path. The first round has the same fault on FR3 and YAM (7.0 and 3.5 mm); on UR5e the bit passed 1.6 mm clear.
- **The arm was asked for what it cannot do.** A 10 cm lift at 0.6 m/s wants 10 m/s2, and at a change of tool the wrist had to turn a quarter turn in 12 ms. Every joint stood at its torque limit. Now a tool speeds up by at most 2.5 m/s2 and the wrist turns at 1.5 rad/s; the fastest joint then moves at 1.6 rad/s on UR5e, 1.9 on FR3 and 2.6 on YAM. Round one still has the hard starts.
- **The foot gave way when the plug rubbed.** It took only the contacts' own force. With the gripper a little off, the nose rubbed in the header and the pull lifted the board 18 mm. The foot is now a spring that pushes with 30 N. A plug that is gripped 0.2 mm and 0.2 degrees off comes out, and the board rises 0.3 mm at most; over all of round two's runs, 1.4 mm. With no foot it stays in and the board lifts 17 mm.
- **The pads' area was three times too large.** `build.py` took the box around each heat block, 264 cm2 in all. The pads' real shape, from the drawing's own solids, is 85 cm2 in 138 patches. Every force from the pads was about three times too high. The drawing now hands over its blocks (`block_pieces` in `cell-solids.json`), and every trial, film, planted fault and sensitivity of round two ran again.
- **With those forces, the first screw's release threw the board** 0.67 mm into a boss in one trial, because the pads' push follows the solver one step late. The judge threw that trial out. With the real area the same trial goes no deeper than 0.15 mm.
- **The end posts stood where the screwdriver works.** This is a fault of round one's nest. They moved to 46 mm from the end screws, and round one's trials with the nest were run again.

## Round three: any robot

The question of round three: given control of a hand's place in space, with this much force, torque, freedom and precision, can the device be built and taken apart? No code names a robot. A robot is a file, and [`worlds/robots/README.md`](../worlds/robots/README.md) says how to add one.

- **`perfect` is not a robot.** It is a hand that goes where it is told: three slides and three hinges. What it feels at the wrist is what the job asks of any robot (`needs`), and what it does with a drawn error is how much error each step stands (`sweep`).
- **The error is the robot's own.** It is drawn anew each time the hand moves more than 30 mm sideways: up to the size named, in any direction, and as much up or down. On a short way straight down it stays the same. `mm` is this error, `lean` a tool held out of plumb in degrees, `soft` the hand's stiffness in N/m.
- **In a sweep each step starts from a good state**, so one step's fault does not hide the next one's. Three of the eight lid screws are driven in each sweep run. In a whole run (`run`) everything that a step leaves behind stays, and all eight are driven.
- **Two hands.** The bench is laid out for a robot that faces the box's long side: board tray on its right, lid tray on its left. For revision B the hands take turns. For revision A's lead, ring and nut (`pair.py`) the right hand holds while the left works.
- **A place to stand is looked for first** (`stand`): both hands must follow the whole plan with room at every joint, clear of the bench, the chest and each other.
- **The body is still.** Waist, legs and wheels are locked where the file says.

**What round three found** (22 December 2026). Each count is whole runs, build and teardown, of runs tried, with the box 1 mm out of place. The tables of every step are in `results/cell/any/verdicts.json`.

| Robot | Error left in its hand | Whole job |
| --- | --- | --- |
| `perfect` | 0.2 mm; 0.5 mm | 2 of 2; 1 of 2, where a screw missed its thread |
| `talos` | 0; 0.2 mm | 1 of 1; 1 of 1 |
| `apollo` | 0; 0.2 mm | 1 of 1; 1 of 1 |
| `rby1` | 0; 0.05; 0.2 mm | 1 of 1 each |
| `ur5e` | 0.2 mm | 1 of 1 |
| `g1` | | no place to stand found from which it reaches everything, in about 650 looks; board and lid done from a place of their own |

- **Every step of revision B holds with the hand 0.3 mm off.** Finding the box fails first, at 0.5 mm, against a limit that is a choice. The board and the lid's screws fail at 1 mm. The plugs, the lid and most of the teardown hold at 2 mm, the most tried.
- **Tilt:** placing the lid holds at 0.5 degrees and fails at 1. A hand as soft as 2,000 N/m does every step.
- **Revision A with two hands:** the ring and the nut hold at 0.3 mm, the lead at 0.75 mm, 6 tries each. The held lid may tilt by only 0.05 to 0.1 degrees, because it is held 280 mm from its stud.
- **Few runs.** They show where a step stops, not how often it fails.

**Faults of round three, found and mended:**

- **A copied state did not wake its bodies**, and a step begun from it crashed. All of them are woken now.
- **The two forearms went through each other by 28 mm** in the first layout of the two-handed steps. The hands changed jobs, and the search for a place now measures arm against arm.
- **A ring caught on the flat edge of its stud.** Two flat edges met in the engine as no real chamfer does. The stud's chamfer is now a cone.
- **The judge passed a ring that went by its stud.** It read only how far along the stud the ring was. With the lid 3 degrees askew the ring went past 14 mm beside it, and 15 such tries passed. Now the stud's end has to stand inside the hole where they meet, and a lead inside its opening. No figure for an error in place changed. The fault is planted in the tests.
- **A tilt was put on in one tick, and threw the board 3 m.** It now comes on over the move, as the error in place does. The first tilt runs were thrown away.
- **The peak torque said 100 % at once.** The first instant of each run, before the arm carries its own weight, counted as a peak. The judge now reads the load smoothed over 0.1 s, and the raw peak stays in the file.
- **RB-Y1 did every step while it was off its plan.** First its right shoulder came to its end stop on the way to the board's tray, and the hand swung 54 mm wide in the air. In the next run its left shoulder did so with the lid, and the hand was 2 mm off. Three things were wrong. The search for a place to stand left out the first of these moves. It stepped along the way more coarsely than a run, so the elbow drifted another way. And the judge did not look. Now the search takes the job's own path, on this robot's bench, and rehearses it tick by tick in the job's own time. The judge fails a run whose hand was more than 1 mm off its plan. From the posture that failed, the rehearsal stops at the same move.
- **RB-Y1's wrist fluttered between its torque limits.** Its open model gives every joint 4,000 N m/rad, the 8 N m wrist too. It now takes the rule's gains, as TALOS and Apollo do, and all its runs were made again.
- **A lead that was still sliding out was read as stuck.** The cell now looks for up to 2 s.
- **The wrist's torque passed when nothing had been worked out to hold it against.** It is "not known" then. The fault is planted in the tests.
- **The job file began each step with the tool before it going away**, under the new tool's name, and named the wrong bench. A path now starts at the first place of the step's own tool.

```bash
bazel-bin/cell/cell any .
```

`hands.py` and `pair.py` list their commands at the top of each file.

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

```bash
bazel-bin/cell/cell build . results/cell/build results/cell/build/build-*.json
```

The trials need a Python that has MuJoCo; on pop-os it is `~/projects/stack-tools/mujoco/bin/python`. Round two: `build.py REV place OUT ARM` finds where the arm stands, `build.py REV run OUT ARM blind|touch MMS N JOBS` runs the trials, `build.py REV canary OUT` runs the planted faults, then `cell build . OUT FILE...` judges them. Set `CELL_DT=0.001` for the 1 ms step that the main sets use. A whole build and teardown takes about four minutes of one core. Round one: `run.py reach ARM OUT` comes first, then `run.py trials OUT ARMS WAYS MMS N lid|full JOBS`, then `cell judge . OUT FILE...`. A lid trial takes about 2 to 5 seconds of one core and a full one about 90.

## How the judge finds a cause

The same arm, with the same error, tries the lid with no guide, with posts in the nest and with pins in the rim. One that another guide cures is the design's or the nest's. One that no guide cures, and that another arm does not have in the same case, is the arm's. One that neither cures is the arm's or the cell's. A failure at no error at all is the design's, if no other arm passes it. Judge all the files of one kind together, or a cure goes unseen. Each planted fault has to fail: no vacuum, a screw 1.25 times too fat, and in the tests of the judge a loose, crossed, shallow and proud screw.
