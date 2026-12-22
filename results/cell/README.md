# Results of the assembly cell, 21 December 2026

Made by `cell/`. The `trials-*.json`, `reach-*.json`, `board-in.json` and `canaries.json` files are raw states from MuJoCo 4.2.0, and nothing in them is judged. `verdicts.json`, `kit.json`, `arms.json`, `buy.json` and `teardown.json` are written by the Rattle crate.

- **trials-lid**: the lid only, placed and let go.
- **trials-full**: the lid and its eight screws.
- **pictures**: states that the physics reached. The bench stands 30 mm higher than in the physics, and the legs under the posts and the stand are drawn only. In the two pictures of the board no robot holds it: they are places on the path that the search of the shapes found.

Judge the trials again:

```bash
bazel-bin/cell/cell judge . results/cell results/cell/trials-*.json
```
