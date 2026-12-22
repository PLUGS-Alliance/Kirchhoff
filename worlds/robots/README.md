# A robot is a file

Each `ID.json` here is one robot, as the cell needs to know it. The build and the teardown (`cell/hands.py`, `cell/pair.py`)
read nothing else about it, so another robot slots in by its file alone. No code names a robot.

| File | Robot | Hands | From |
|---|---|---|---|
| `perfect.json` | two hands that go where they are told, at any place in space | 2 | made here: three slides and three hinges each |
| `rby1.json` | Rainbow Robotics RB-Y1 | 2 | an open model |
| `talos.json` | PAL Robotics TALOS | 2 | an open model |
| `apollo.json` | Apptronik Apollo | 2 | an open model |
| `g1.json` | Unitree G1 | 2 | an open model |
| `ur5e.json` | Universal Robots UR5e, the second round's arm | 1 | `worlds/robots.json` |

`sources.json` holds what a model file does not: the robot's name, where its model is from (repository, commit, licence),
which way its palm points, a box round its chest, its maker's own figures with where each was read, and what is a guess.

## The job is a file too

`results/cell/any/job.json` is what the work asks of any robot, with no robot in it. For each step: how many hands at once,
the tool, every place in space that the tool's tip goes to and how fast, the push, side force, turning and bending that the
hand feels, the seconds, and how much error the step stood. It also names what was not worked out and what was not tried. A
planner for another robot can start from that file without our simulator.

## What a file holds

| Field | What it is |
|---|---|
| `hands.right`, `hands.left` | each hand: a chain of `links` from the body to the wrist. One hand is enough; it then holds every tool in turn |
| a link | `type` (hinge or slide), `pos` and `quat` from the link before, `axis`, `range`, `torque` (N m, or N for a slide), `mass`, `com`, `inertia`, `armature`, `damping`, `friction`, and the joint's own position gains `kp` and `kv`, or null |
| `palm` | which way the palm points from the last link, and how far a held tool's handle is from it |
| `body` | a box round the chest, so that an arm is not sent through it, and how far the body can lean |
| `held_still` | the joints that the simulation keeps still: legs, wheels, waist, neck, fingers |
| `figures` | its maker's figures: height, load, repeatability. A figure that was not found is null, and never counts as a pass |
| `gains` | `model` (its own) or `rule` (`worlds/any.json`, `hand.gain`), with `gains_why` |
| `guesses` | what in the file nobody has read |

Lengths are in metres, angles in radians, masses in kilograms.

## To slot in another robot

1. Get its model as a MuJoCo text file. Do not copy the model here: only the figures come in.
2. Add its entry to `sources.json`: the name, the source, the commit, the licence, the palm and the chest.
3. `python cell/robot.py take MODEL.xml ID worlds/robots/ID.json --stand CHEST --right LAST_RIGHT_LINK --left LAST_LEFT_LINK --about worlds/robots/sources.json`
4. `python cell/hands.py ID B stand results/cell/any` looks for a place to stand from which both hands follow the whole plan.
5. `CELL_DT=0.001 python cell/hands.py ID B run results/cell/any 1 0,0.1 3` does the whole job: the box 1 mm off, the robot 0 and 0.1 mm out by itself, three times each.
6. Add `ID` to `robots` in `worlds/any.json`, then `bazel run //cell -- any $PWD` judges it, step by step.

A robot with no MuJoCo model can be written by hand: `python cell/robot.py show worlds/robots/ur5e.json` prints one as a pattern.

What the robot has to bring that this file cannot say: how far its hand is from where it believes it is, at the bench, over a
working day. No humanoid's maker that we found has measured that. It is the figure to ask for first.
