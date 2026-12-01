# Vendored source

## `pi`

Pi, the agent harness, from source.

| | |
| --- | --- |
| Source | https://github.com/earendil-works/pi |
| Release | v1.7.0, published 27 November 2026 |
| Commit | fb0fe823539f6d04850f6e34748c01f01f212e1f |
| Tree | 12bd22b80a5e430b42054f55b5cf7885320950fb |
| Licence | MIT. Its text is `pi/LICENSE` |
| Vendored | 1 December 2026 |

The directory is the whole tree of that commit, with nothing added, changed or left out: 5,244 files. `git write-tree --prefix=vendor/pi/` gives the tree above, which is how to check that it is still so.

Nothing here is built or run on this machine. `graphreact-lab` builds an image from it, with `crates/graphreact-lab/pi/Dockerfile`: its dependencies are installed from its own lock file, with `npm ci --ignore-scripts`, and it is built with its own `build:offline`. See `docs/lab/README.md`.

To move to another commit, replace the directory with that commit's tree, and change the table.
