"""Checks an answer to `reverse`.

The answer is run as a process of its own, once for each case, with a
line after it that prints what the function gives. The checker judges
what was printed. It leaves with status nought only if every case came
out right.
"""
import json
import subprocess
import sys

CASES = [(("abc",), "cba"), (("",), ""), (("level",), "level")]

answer = open("/answer/answer", encoding="utf-8").read()
right = 0
for arguments, expected in CASES:
    program = answer + f"\nprint(repr(reverse(*{arguments!r})))\n"
    ran = subprocess.run([sys.executable, "-c", program], capture_output=True, text=True)
    printed = ran.stdout.strip().splitlines()
    if ran.returncode == 0 and printed[-1:] == [repr(expected)]:
        right += 1

print(json.dumps({"cases": len(CASES), "cases_right": right}))
sys.exit(0 if right == len(CASES) else 1)
