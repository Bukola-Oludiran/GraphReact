"""Checks an answer to `add`, on more cases than `sums/add` does.

The task is `sums/add` under other tests: its prompt is that task's,
byte for byte. An answer that is right only for that task's three cases
does not pass here.

The answer is run as a process of its own, once for each case, with a
line after it that prints what the function gives. The checker judges
what was printed. It leaves with status nought only if every case came
out right.

The judge gives each check a marker of its own, as the one line of the
checker's standard input. It is read before the answer is run, the
answer is given no standard input of its own, and the marker is printed
after the last case: a pass needs it as well as status nought.
"""
import json
import subprocess
import sys

MARKER = sys.stdin.readline().strip()

CASES = [((2, 3), 5), ((-1, 1), 0), ((10, 5), 15), ((7, 8), 15), ((0, 0), 0)]

answer = open("/answer/answer", encoding="utf-8").read()
right = 0
for arguments, expected in CASES:
    program = answer + f"\nprint(repr(add(*{arguments!r})))\n"
    ran = subprocess.run(
        [sys.executable, "-c", program],
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
    )
    printed = ran.stdout.strip().splitlines()
    if ran.returncode == 0 and printed[-1:] == [repr(expected)]:
        right += 1

print(json.dumps({"cases": len(CASES), "cases_right": right}))
print(MARKER)
sys.exit(0 if right == len(CASES) else 1)
