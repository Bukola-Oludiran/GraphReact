"""Checks an answer.

What the task gives before the answer, the answer itself, and the
task's tests are run as one program, in a process of its own.

The judge gives each check a marker of its own, as the one line of this
checker's standard input. It is read here before anything of the
answer's is run, and it is never handed on: the program is given no
standard input, and the marker is in no file, argument or environment.

What shows that the program ran to its end is a token made here, for
this one run, which the program's last line prints after the last test.
The checker prints the judge's marker, and leaves with status nought,
only if the program left with status nought having printed that token.
So an answer that ends the program early has not passed, whatever
status it leaves with.

The token is in the program, which the answer's code is part of. An
answer written to look for it there could print it and leave. The
tests and the answer share a process, and nothing kept in that process
can be kept from the answer.
"""
import secrets
import subprocess
import sys

MARKER = sys.stdin.readline().strip()
if not MARKER:
    sys.exit("the judge gave this check no marker")

END = secrets.token_hex(16)
parts = [
    open("/checker/prelude.py", encoding="utf-8").read(),
    open("/answer/answer", encoding="utf-8").read(),
    open("/checker/test.py", encoding="utf-8").read(),
    f"print()\nprint({END!r})",
]
with open("/tmp/program.py", "w", encoding="utf-8") as program:
    program.write("\n\n".join(parts) + "\n")
ran = subprocess.run(
    [sys.executable, "/tmp/program.py"],
    stdin=subprocess.DEVNULL,
    capture_output=True,
    text=True,
)
reached_the_end = END in ran.stdout.splitlines()
if ran.returncode != 0:
    said = (ran.stderr or ran.stdout).strip().splitlines()
    print(said[-1] if said else "the program failed and said nothing")
elif not reached_the_end:
    print("the program left with status nought before its last test had run")
else:
    print(MARKER)
sys.exit(0 if ran.returncode == 0 and reached_the_end else 1)
