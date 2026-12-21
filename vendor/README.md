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

## `pi-model-catalog.json`

Pi's build needs its catalogue of models, which is not in its source tree: the build of a checkout fetches it. The source pins one revision of it by hash, in `pi/nix/model-catalog.json`, and Pi's own offline build puts that revision in place and fetches nothing. This file is that revision.

| | |
| --- | --- |
| Source | `https://pi.dev/api/models/revisions/<revision>?types=chat,image,classifier` |
| Revision | sha256-2f6cbe020a6095e2cd6279b360702a5710daccd35a7d105e74f8bedacb503754 |
| Size | 1,022,197 bytes |
| Fetched | 1 December 2026 |

The revision is the SHA-256 of the file, so `shasum -a 256 vendor/pi-model-catalog.json` checks it against the pin.

## How they are used

Nothing here is built or run on this machine. `graphreact-lab` builds an image from it, with `crates/graphreact-lab/pi/Dockerfile`: its dependencies are installed from its own lock file, with `npm ci --ignore-scripts`, the catalogue is put in place with its own `hydrate-model-catalog.ts`, and it is built with its own `build:offline`. See `docs/lab/README.md`.

To move to another commit, replace the directory with that commit's tree, and change the table.
