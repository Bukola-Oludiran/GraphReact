# MBPP, a sample of its hand-checked set, as tasks for the lab

| | |
| --- | --- |
| Source | https://github.com/google-research/google-research |
| Commit | f82046ba5aabbbb427dbfd38a254d26bff08b533 |
| File | `mbpp/sanitized-mbpp.json` |
| SHA-256 of the file | ca95deaa9a01ef0a6f439f88bcf0dd3db3563d22f22aad6cae04ebb9a8d8c8e9 |
| Licence | CC BY 4.0, by its dataset card. See `NOTICE.md`, beside this file. |
| Tasks here | 200, a sample of the file's 427 |
| Image | `python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89` |

Made by `../convert.py`. The file is the part of MBPP that its authors checked by hand.

## The sample

200 problems, chosen with the seed 20261201: the problems' ids in rising order, sampled with Python's `random.Random(seed).sample(ids, 200)`. That choice may not be the same under every version of Python, so the ids chosen are listed here, and they are what the sample is:

14, 17, 20, 57, 58, 61, 62, 65, 69, 74, 77, 79, 84, 86, 87, 89, 91, 93, 94, 95, 98, 100, 104, 105, 108, 113, 115, 123, 124, 127, 128, 131, 138, 142, 143, 145, 160, 161, 162, 164, 166, 167, 168, 170, 172, 223, 224, 227, 228, 229, 235, 237, 239, 242, 245, 246, 249, 250, 251, 253, 255, 257, 259, 260, 262, 265, 271, 272, 273, 278, 280, 282, 283, 284, 287, 290, 294, 295, 296, 297, 299, 301, 305, 307, 388, 389, 393, 394, 396, 398, 400, 409, 410, 412, 413, 414, 415, 417, 419, 422, 426, 429, 431, 432, 433, 436, 437, 438, 440, 442, 443, 444, 450, 452, 453, 457, 460, 461, 462, 463, 464, 471, 474, 475, 476, 477, 555, 557, 558, 560, 562, 563, 564, 566, 569, 574, 577, 579, 582, 584, 585, 586, 587, 590, 591, 594, 595, 597, 599, 600, 603, 605, 606, 608, 612, 614, 615, 616, 620, 629, 631, 632, 635, 638, 639, 643, 722, 730, 733, 734, 736, 737, 738, 744, 746, 747, 751, 752, 756, 765, 771, 775, 777, 778, 779, 780, 781, 782, 787, 788, 790, 791, 794, 798, 799, 800, 804, 805, 806, 808

## Each task

- The task is named by the problem's `task_id`, in four digits: problem 2 is `mbpp/0002`.
- `prompt.md` is the problem's `prompt`, and then the first of its tests and no other, under the words "Your code will be checked by tests like this one". One test is shown because it is what names the function the problem wants and shows how it is called.
- `checker/prelude.py` is the problem's `test_imports`, and `checker/test.py` is every test of its `test_list`, the one shown and the ones not, one assertion to a line.
- `checker/check.py` is the same for every task. It runs the three as one program, and passes only if that program ran to its end: see the file.
- The problem's own solution, its `code`, is `../reference/mbpp/<task_id>.py`. It is no part of the task.

Nothing of a problem was changed but line endings.
