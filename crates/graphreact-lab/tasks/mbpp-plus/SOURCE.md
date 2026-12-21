# MBPP+, as tasks for the lab

| | |
| --- | --- |
| Source | https://github.com/evalplus/mbppplus_release |
| Release | v0.2.0 |
| File | `MbppPlus-OriginFmt.jsonl.gz` |
| SHA-256 of the file | 7a5aec547b134fa297ee6c45f829298aa3f58de02547b8d8a5c3d85d9cb10efc |
| Licence | Apache-2.0. Its text is in `LICENSE`, beside this file. The tasks themselves are MBPP's, under CC BY 4.0: see `../mbpp/NOTICE.md`. |
| Tasks here | 168: those of the file's 378 that are in the lab's sample of MBPP, but for 2 |
| Image | `python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89` |

Made by `../convert_plus.py`, beside `../mbpp`. For each problem:

- The task has the name of the task of `mbpp` it is: problem 2 is `mbpp-plus/0002`.
- `prompt.md` and `checker/prelude.py` are that task's, byte for byte. So a task here shows the same one test as there, which is MBPP's and not one of the release's.
- `checker/test.py` is the release's `test`. It calls the function by the name MBPP's tests call it.
- The release's own solution, its `code`, is `../reference/mbpp-plus/<task_id>.py`. It is no part of the task.
- `checker/check.py` is the same as `humaneval`'s and `mbpp`'s. It runs what is before the answer, the answer and the tests as one program, and passes only if that program ran to its end: see the file.
- The tests are the release's, but for one line. They import numpy, to ask whether a value is an array and whether two values are close, and the image a checker runs in has no numpy. That line is replaced by a class that stands in for the four names the tests use. It says in itself what it does, and where it is not numpy.
- The release gives the tests of each problem as one text, the inputs and what each should give written out in it. Nothing is worked out when a task is made, and no solution is run.
- A task has sixty seconds for all of its tests together, where a task of the first two sets has ten. Sixty seconds is the most EvalPlus gives a task. Within it EvalPlus limits each test by how long its own solution took, and the judge here limits only the whole. Memory is the judge's own 256 MB, where EvalPlus allows 4 GB.

## What of the sample is not here

MBPP+ left out some of MBPP's hand-checked problems. 30 of the sample's 200 are among them, and have no task here:

115, 143, 164, 228, 229, 246, 249, 295, 307, 393, 396, 400, 417, 431, 438, 442, 443, 444, 452, 461, 464, 574, 582, 584, 595, 738, 746, 747, 756, 779

And 2 that are in both are no task here, because the release's own solution does not pass the release's tests where this lab runs them:

- Problem 255: its tests have its own solution list every combination for inputs so large that it is killed for memory, at 256 MB and at 2 GB alike.
- Problem 590: its tests want a number to its last digit, and the release's own solution gives that digit otherwise on the processor this lab's checkers run on: `-2.1587989303424644` where the tests have `-2.158798930342464`.
