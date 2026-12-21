# HumanEval, as tasks for the lab

| | |
| --- | --- |
| Source | https://github.com/openai/human-eval |
| Commit | b9453e8f1865df0a0057a1383767caa400acfbcf |
| File | `data/HumanEval.jsonl.gz` |
| SHA-256 of the file | b796127e635a67f93fb35c04f4cb03cf06f38c8072ee7cee8833d7bee06979ef |
| Licence | MIT. Its text is in `LICENSE`, beside this file. |
| Tasks here | 164, every problem of the file |
| Image | `python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89` |

Made by `../convert.py`. For each problem:

- The task is named by the problem's number, in three digits: `HumanEval/7` is `humaneval/007`.
- `prompt.md` asks for the function to be completed and shows the problem's `prompt`, which is the function's signature and docstring with whatever stands before them.
- `checker/prelude.py` is that same `prompt`. It is run before the answer, so that the imports and helpers a problem gives are there. An answer that gives the whole function defines it again, after.
- `checker/test.py` is the problem's `test`, and then a call of its `check` on the function the problem names.
- `checker/check.py` is the same for every task. It runs the three as one program, and passes only if that program ran to its end: see the file.
- The problem's own solution, `prompt` and `canonical_solution` together, is `../reference/humaneval/<number>.py`. It is no part of the task.

Nothing of a problem was changed but line endings.
