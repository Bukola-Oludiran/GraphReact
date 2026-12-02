#!/usr/bin/env python3
"""Turn HumanEval and MBPP's hand-checked set into the lab's task format.

    convert.py <HumanEval.jsonl.gz> <sanitized-mbpp.json> <tasks dir>

Each input is checked against the hash recorded here, so the tasks can
be made again from the same bytes and from no others. Given the same
inputs it writes the same files.

A task is a directory: `prompt.md`, `task.json`, and `checker/`. What
each set's tasks were made from, and how, is written to the set's
`SOURCE.md`. A solution that passes each task is written beside the
sets, under `reference/`, and is no part of any task.
"""
import gzip
import hashlib
import json
import random
import sys
from pathlib import Path

# The image every checker runs in, pinned by digest.
IMAGE = "python@sha256:c5ba3deef00c7758561a0f03c26f44f10589263d40e732b8748e0d1f38f6dd89"

HUMANEVAL = {
    "repository": "https://github.com/openai/human-eval",
    "commit": "b9453e8f1865df0a0057a1383767caa400acfbcf",
    "path": "data/HumanEval.jsonl.gz",
    "sha256": "b796127e635a67f93fb35c04f4cb03cf06f38c8072ee7cee8833d7bee06979ef",
    "licence": "MIT. Its text is in `LICENSE`, beside this file.",
}
MBPP = {
    "repository": "https://github.com/google-research/google-research",
    "commit": "f82046ba5aabbbb427dbfd38a254d26bff08b533",
    "path": "mbpp/sanitized-mbpp.json",
    "sha256": "ca95deaa9a01ef0a6f439f88bcf0dd3db3563d22f22aad6cae04ebb9a8d8c8e9",
    "licence": "CC BY 4.0, by its dataset card. See `NOTICE.md`, beside this file.",
}
# The sample of MBPP: how many, and the seed they were chosen with.
MBPP_SAMPLE = 200
MBPP_SEED = 20261201

# The checker of every task. It runs what the task gives before the
# answer, the answer, and the task's tests, as one program in a process
# of its own. The judge's marker stays with the checker: the last line
# of that program prints a token the checker made for this one run, and
# the checker prints the marker only if the program left with status
# nought having printed that token.
CHECK = '''"""Checks an answer.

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
    f"print()\\nprint({END!r})",
]
with open("/tmp/program.py", "w", encoding="utf-8") as program:
    program.write("\\n\\n".join(parts) + "\\n")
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
'''

TASK_JSON = json.dumps({"run": ["python3", "/checker/check.py"]}) + "\n"


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def clean(text):
    """One kind of line ending, and one newline at the end."""
    return text.replace("\r\n", "\n").replace("\r", "\n").rstrip("\n") + "\n"


def write(path, text):
    """Write a file, unless it already says just this."""
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.exists() and path.read_text(encoding="utf-8") == text:
        return
    path.write_text(text, encoding="utf-8")


def write_task(root, set_name, name, prompt, prelude, test, reference):
    task = root / set_name / name
    write(task / "prompt.md", prompt)
    write(task / "task.json", TASK_JSON)
    write(task / "checker" / "check.py", CHECK)
    write(task / "checker" / "prelude.py", prelude)
    write(task / "checker" / "test.py", test)
    write(root / "reference" / set_name / f"{name}.py", reference)


def source_md(title, source, made, lines):
    return "\n".join(
        [
            f"# {title}",
            "",
            "| | |",
            "| --- | --- |",
            f"| Source | {source['repository']} |",
            f"| Commit | {source['commit']} |",
            f"| File | `{source['path']}` |",
            f"| SHA-256 of the file | {source['sha256']} |",
            f"| Licence | {source['licence']} |",
            f"| Tasks here | {made} |",
            f"| Image | `{IMAGE}` |",
            "",
            *lines,
            "",
        ]
    )


def humaneval(path, root):
    problems = [json.loads(line) for line in gzip.open(path, "rt", encoding="utf-8")]
    for problem in problems:
        number = int(problem["task_id"].split("/")[1])
        code = clean(problem["prompt"])
        prompt = (
            "Complete this Python function.\n\n"
            f"```python\n{code}```\n\n"
            "Give the whole function: its signature, its body, and any imports it needs.\n"
        )
        test = clean(problem["test"]) + f"\n\ncheck({problem['entry_point']})\n"
        reference = clean(problem["prompt"] + problem["canonical_solution"])
        write_task(root, "humaneval", f"{number:03d}", prompt, code, test, reference)
    write(root / "humaneval" / "set.json", json.dumps({"image": IMAGE}) + "\n")
    write(
        root / "humaneval" / "SOURCE.md",
        source_md(
            "HumanEval, as tasks for the lab",
            HUMANEVAL,
            f"{len(problems)}, every problem of the file",
            [
                "Made by `../convert.py`. For each problem:",
                "",
                "- The task is named by the problem's number, in three digits: `HumanEval/7` is `humaneval/007`.",
                "- `prompt.md` asks for the function to be completed and shows the problem's `prompt`, which is the function's signature and docstring with whatever stands before them.",
                "- `checker/prelude.py` is that same `prompt`. It is run before the answer, so that the imports and helpers a problem gives are there. An answer that gives the whole function defines it again, after.",
                "- `checker/test.py` is the problem's `test`, and then a call of its `check` on the function the problem names.",
                "- `checker/check.py` is the same for every task. It runs the three as one program, and passes only if that program ran to its end: see the file.",
                "- The problem's own solution, `prompt` and `canonical_solution` together, is `../reference/humaneval/<number>.py`. It is no part of the task.",
                "",
                "Nothing of a problem was changed but line endings.",
            ],
        ),
    )
    return len(problems)


def mbpp(path, root):
    problems = json.loads(Path(path).read_text(encoding="utf-8"))
    by_id = {problem["task_id"]: problem for problem in problems}
    chosen = sorted(random.Random(MBPP_SEED).sample(sorted(by_id), MBPP_SAMPLE))
    for task_id in chosen:
        problem = by_id[task_id]
        tests = clean("\n".join(problem["test_list"]))
        # Only the first test is shown. The checker uses every one.
        shown = clean(problem["test_list"][0])
        prompt = (
            f"{problem['prompt'].strip()}\n\n"
            "Your code will be checked by tests like this one:\n\n"
            f"```python\n{shown}```\n"
        )
        prelude = clean("\n".join(problem["test_imports"])) if problem["test_imports"] else "\n"
        write_task(root, "mbpp", f"{task_id:04d}", prompt, prelude, tests, clean(problem["code"]))
    write(root / "mbpp" / "set.json", json.dumps({"image": IMAGE}) + "\n")
    listed = ", ".join(str(task_id) for task_id in chosen)
    write(
        root / "mbpp" / "SOURCE.md",
        source_md(
            "MBPP, a sample of its hand-checked set, as tasks for the lab",
            MBPP,
            f"{len(chosen)}, a sample of the file's {len(problems)}",
            [
                "Made by `../convert.py`. The file is the part of MBPP that its authors checked by hand.",
                "",
                "## The sample",
                "",
                f"{MBPP_SAMPLE} problems, chosen with the seed {MBPP_SEED}: the problems' ids in rising order, sampled with Python's `random.Random(seed).sample(ids, {MBPP_SAMPLE})`. That choice may not be the same under every version of Python, so the ids chosen are listed here, and they are what the sample is:",
                "",
                listed,
                "",
                "## Each task",
                "",
                "- The task is named by the problem's `task_id`, in four digits: problem 2 is `mbpp/0002`.",
                "- `prompt.md` is the problem's `prompt`, and then the first of its tests and no other, under the words \"Your code will be checked by tests like this one\". One test is shown because it is what names the function the problem wants and shows how it is called.",
                "- `checker/prelude.py` is the problem's `test_imports`, and `checker/test.py` is every test of its `test_list`, the one shown and the ones not, one assertion to a line.",
                "- `checker/check.py` is the same for every task. It runs the three as one program, and passes only if that program ran to its end: see the file.",
                "- The problem's own solution, its `code`, is `../reference/mbpp/<task_id>.py`. It is no part of the task.",
                "",
                "Nothing of a problem was changed but line endings.",
            ],
        ),
    )
    return len(chosen)


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    humaneval_path, mbpp_path, root = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    for path, source in [(humaneval_path, HUMANEVAL), (mbpp_path, MBPP)]:
        if sha256(path) != source["sha256"]:
            sys.exit(f"{path} is not the file this was written for: its SHA-256 is {sha256(path)}")
    print("humaneval:", humaneval(humaneval_path, root), "tasks")
    print("mbpp:", mbpp(mbpp_path, root), "tasks")


if __name__ == "__main__":
    main()
