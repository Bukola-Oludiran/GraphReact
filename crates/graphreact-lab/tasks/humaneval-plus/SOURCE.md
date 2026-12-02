# HumanEval+, as tasks for the lab

| | |
| --- | --- |
| Source | https://github.com/evalplus/humanevalplus_release |
| Release | v0.1.10 |
| File | `HumanEvalPlus-OriginFmt.jsonl.gz` |
| SHA-256 of the file | daa7661c8189924068069b0872a440b491edb60f8bdf431d5957adc88d18bae5 |
| Licence | Apache-2.0. Its text is in `LICENSE`, beside this file. The tasks themselves are HumanEval's, under MIT: see `../humaneval/LICENSE`. |
| Tasks here | 163 of the file's 164 |
| Image | `python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89` |

Made by `../convert_plus.py`, beside `../humaneval`. For each problem:

- The task has the name of the task of `humaneval` it is: `HumanEval/7` is `humaneval-plus/007`.
- `prompt.md` and `checker/prelude.py` are that task's, byte for byte, and not the release's. The release's prompt is HumanEval's for every problem but 115, where it has an import moved to the top.
- `checker/test.py` is the release's `test`, and then a call of its `check` on the function the problem names.
- The release's own solution, its `prompt` and `canonical_solution` together, is `../reference/humaneval-plus/<number>.py`. It is no part of the task.
- `checker/check.py` is the same as `humaneval`'s and `mbpp`'s. It runs what is before the answer, the answer and the tests as one program, and passes only if that program ran to its end: see the file.
- The tests are the release's, but for one line. They import numpy, to ask whether a value is an array and whether two values are close, and the image a checker runs in has no numpy. That line is replaced by a class that stands in for the four names the tests use. It says in itself what it does, and where it is not numpy.
- The release gives the tests of each problem as one text, the inputs and what each should give written out in it. Nothing is worked out when a task is made, and no solution is run.
- A task has sixty seconds for all of its tests together, where a task of the first two sets has ten. Sixty seconds is the most EvalPlus gives a task. Within it EvalPlus limits each test by how long its own solution took, and the judge here limits only the whole. Memory is the judge's own 256 MB, where EvalPlus allows 4 GB.

## What of the file is not here

- Problem 32: its test in this release calls `_poly(*candidate(*inp), inp)`, which takes the answer's one number apart as if it were a list, so that no answer passes it, the release's own solution among them.
