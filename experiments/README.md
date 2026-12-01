# Experiments

Each directory is one experiment: its `plan.json`, and under `out/` what running it made.

    cargo run -p graphreact-lab --bin grx-lab -- run experiments/<name>/plan.json experiments/<name>/out

Run again on the same directory, it carries on from where it stopped, sends nothing that was sent before, and writes the same `results.json` and `manifest.json` once everything is finished.

A run with a real model is started only on Bukola's word. See `docs/lab/README.md`.
