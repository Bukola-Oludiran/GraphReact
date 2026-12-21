"""Checks an answer to `reverse`.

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

CASES = [(("abc",), "cba"), (("",), ""), (("level",), "level")]

answer = open("/answer/answer", encoding="utf-8").read()
right = 0
for arguments, expected in CASES:
    program = answer + f"\nprint(repr(reverse(*{arguments!r})))\n"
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
