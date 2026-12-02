"""Checks an answer.

What the task gives before the answer, the answer itself, and the
task's tests are run as one program, in a process of its own.

The judge gives each check a marker of its own, in the environment. It
is taken out of the environment before anything is run, and the last
line of the program prints it, after the last test. The checker prints
it in its turn, and leaves with status nought, only if the program left
with status nought having printed it. So an answer that ends the
program early has not passed, whatever status it leaves with.
"""
import os
import subprocess
import sys

MARKER = os.environ.pop("GRX_LAB_MARKER", "")
if not MARKER:
    sys.exit("the judge gave this check no marker")

parts = [
    open("/checker/prelude.py", encoding="utf-8").read(),
    open("/answer/answer", encoding="utf-8").read(),
    open("/checker/test.py", encoding="utf-8").read(),
    f"print()\nprint({MARKER!r})",
]
with open("/tmp/program.py", "w", encoding="utf-8") as program:
    program.write("\n\n".join(parts) + "\n")
ran = subprocess.run([sys.executable, "/tmp/program.py"], capture_output=True, text=True)
reached_the_end = MARKER in ran.stdout.splitlines()
if ran.returncode != 0:
    said = (ran.stderr or ran.stdout).strip().splitlines()
    print(said[-1] if said else "the program failed and said nothing")
elif not reached_the_end:
    print("the program left with status nought before its last test had run")
else:
    print(MARKER)
sys.exit(0 if ran.returncode == 0 and reached_the_end else 1)
