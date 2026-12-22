# Results of the assembly cell, 21 and 22 December 2026

Made by `cell/`. MuJoCo 4.2.0 writes raw states, and nothing in them is judged. The Rattle crate reads them and writes the verdicts.

| Files | From | What they hold |
| --- | --- | --- |
| `kit.json`, `arms.json`, `buy.json`, `teardown.json` | the crate | The kit of both revisions, the arms, the simulated orders, the ways to a partner |
| `trials-*.json`, `reach-*.json`, `board-in.json`, `canaries.json` | MuJoCo | Round one: the lid, then the lid and its eight screws, on revision A |
| `verdicts.json` | the crate | Round one, judged |
| `build/build-*.json`, `build/place-*.json` | MuJoCo | Round two: 68 runs of the whole build and the teardown of A and B, and where each arm stands |
| `build/checks/` | MuJoCo | Six runs with a planted fault, five with half the time step, two with wire that bends four times as hard |
| `build/build-verdicts.json` | the crate | Round two, judged: each step done, failed or not attempted, with its cause |
| `../../handover/from-cell.json` | the crate | What the whole-life test takes from this cell |

- **trials-lid**: the lid only, placed and let go. **trials-full**: the lid and its eight screws.
- **posts-moved/** holds the 168 trials with posts that ran again on 22 December, after the two end posts moved out of the screwdriver's way, with their own `verdicts.json` and three checks of the arm's path. The files beside it are round one as it was on 21 December. All 386 of those trials had come out the same, digit for digit, on the installed MuJoCo before the posts moved.
- **pictures** and **build/pictures**: states that the physics reached. The pink sheet is drawn over the whole outline of the heat blocks. The real pads are smaller: 85 cm² in all. The bench stands 30 mm higher than in the physics, and the legs under the posts and the stand are drawn only. In round one's two pictures of the board no robot holds it: they are places on the path that the search of the shapes found.
- **Revision A's own `results/micro-inverter/materials.json` is older than its drawing.** It says 1,749.7 g. The mass of A in the comparison comes from the drawing as it is now, 1,730 g.

Judge the trials again:

```bash
bazel-bin/cell/cell judge . results/cell results/cell/trials-*.json
```

```bash
bazel-bin/cell/cell build . results/cell/build results/cell/build/build-*.json
```

The second command writes `from-cell.json` beside the verdicts. Move it to `handover/`. Judge a file of `build/checks/` by itself, into another folder: every planted fault has to fail, and the other two have to give the same steps as the main runs. On 22 December they did.
