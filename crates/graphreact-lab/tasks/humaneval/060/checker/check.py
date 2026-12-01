"""Checks an answer.

What the task gives before the answer, the answer itself, and the
task's tests are run as one program, in a process of its own. The
checker leaves with status nought only if that program does.
"""
import subprocess
import sys

parts = [
    open("/checker/prelude.py", encoding="utf-8").read(),
    open("/answer/answer", encoding="utf-8").read(),
    open("/checker/test.py", encoding="utf-8").read(),
]
with open("/tmp/program.py", "w", encoding="utf-8") as program:
    program.write("\n\n".join(parts) + "\n")
ran = subprocess.run([sys.executable, "/tmp/program.py"], capture_output=True, text=True)
if ran.returncode != 0:
    said = (ran.stderr or ran.stdout).strip().splitlines()
    print(said[-1] if said else "the program failed and said nothing")
sys.exit(0 if ran.returncode == 0 else 1)
