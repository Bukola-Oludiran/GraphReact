#!/usr/bin/env python3
"""Turn EvalPlus's HumanEval+ and MBPP+ into task sets for the lab.

    convert_plus.py <HumanEvalPlus-OriginFmt.jsonl.gz> <MbppPlus-OriginFmt.jsonl.gz> <tasks dir>

The two are the tasks of HumanEval and MBPP under many times the tests.
Here each is a set of its own, `humaneval-plus` and `mbpp-plus`, made
beside the lab's `humaneval` and `mbpp`, which have to be in the tasks
directory already: a task here takes its prompt, and what is run before
the answer, from the task of the same name there, byte for byte. Only
the tests are EvalPlus's. So an answer that was written to a task of
`humaneval` or `mbpp` is an answer to the task of the same name here.

`mbpp-plus` has the tasks that are both in MBPP+ and in the lab's sample
of MBPP.

Each input is checked against the hash recorded here. Given the same
inputs, and the same two sets beside, it writes the same files.
"""
import gzip
import json
import sys
from pathlib import Path

# The first two sets' converter is beside this one. Importing it leaves
# nothing behind in the tasks directory.
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from convert import CHECK, IMAGE, clean, sha256, write  # noqa: E402

# A task here has sixty seconds for all of its tests together, where a
# task of the first two sets has the judge's ten. EvalPlus limits each
# test by how long its own solution took, and a task as a whole to sixty
# seconds: `EVALPLUS_TIMEOUT_PER_TASK` in its `evalplus/eval/__init__.py`.
# Some tasks' own solutions take longer than ten seconds over the tests
# there are here.
TIME_MS = 60_000
TASK_JSON = json.dumps({"run": ["python3", "/checker/check.py"], "time_ms": TIME_MS}) + "\n"

HUMANEVAL_PLUS = {
    "repository": "https://github.com/evalplus/humanevalplus_release",
    "release": "v0.1.10",
    "path": "HumanEvalPlus-OriginFmt.jsonl.gz",
    "sha256": "daa7661c8189924068069b0872a440b491edb60f8bdf431d5957adc88d18bae5",
    "licence": "Apache-2.0. Its text is in `LICENSE`, beside this file. The tasks themselves are HumanEval's, under MIT: see `../humaneval/LICENSE`.",
}
MBPP_PLUS = {
    "repository": "https://github.com/evalplus/mbppplus_release",
    "release": "v0.2.0",
    "path": "MbppPlus-OriginFmt.jsonl.gz",
    "sha256": "7a5aec547b134fa297ee6c45f829298aa3f58de02547b8d8a5c3d85d9cb10efc",
    "licence": "Apache-2.0. Its text is in `LICENSE`, beside this file. The tasks themselves are MBPP's, under CC BY 4.0: see `../mbpp/NOTICE.md`.",
}

# Problems of the release that are no task here, and why.
# Each was found by putting every problem's own solution to its tests.
HUMANEVAL_LEFT_OUT = {
    32: "its test in this release calls `_poly(*candidate(*inp), inp)`, which takes the answer's one number apart as if it were a list, so that no answer passes it, the release's own solution among them",
}

MBPP_LEFT_OUT = {
    255: "its tests have its own solution list every combination for inputs so large that it is killed for memory, at 256 MB and at 2 GB alike",
    590: "its tests want a number to its last digit, and the release's own solution gives that digit otherwise on the processor this lab's checkers run on: `-2.1587989303424644` where the tests have `-2.158798930342464`",
}

# The one line of EvalPlus's tests that cannot stand: the image a
# checker runs in has no numpy.
NUMPY = "import numpy as np\n"

# What stands in its place. The tests use four names of numpy's and no
# more, which the converter checks.
STAND_IN = '''class np:
    """What these tests use of numpy, where there is no numpy.

    The tests ask whether a value is an array, and whether two values
    are close. With no numpy no value is an array. Two numbers are close
    as numpy has it: when they are equal, or when neither is infinite
    and `|out - exp| <= atol + rtol * |exp|`. Two lists or tuples are
    close when they are as long as each other and close item by item.
    Nothing else is close. Where numpy would stretch one number over a
    list, or refuse a list whose rows differ in length, this does not.
    """

    ndarray = ()
    float64 = float32 = None

    @staticmethod
    def allclose(out, exp, rtol=1e-05, atol=1e-08):
        rows = (list, tuple)
        if isinstance(out, rows) and isinstance(exp, rows):
            return len(out) == len(exp) and all(
                np.allclose(one, other, rtol, atol) for one, other in zip(out, exp)
            )
        numbers = (bool, int, float, complex)
        if not (isinstance(out, numbers) and isinstance(exp, numbers)):
            return False
        if out == exp:
            return True
        infinite = float("inf")
        try:
            if abs(out) == infinite or abs(exp) == infinite:
                return False
            return abs(out - exp) <= atol + rtol * abs(exp)
        except OverflowError:
            return False
'''
NUMPY_NAMES = {"np.ndarray", "np.float64", "np.float32", "np.allclose"}


def tests_of(test, where):
    """A problem's tests, with the stand-in where numpy was imported."""
    import re

    test = clean(test)
    used = set(re.findall(r"\bnp\.\w+", test))
    imports = re.findall(r"^[ \t]*(?:import|from)[ \t]+numpy\b.*\n", test, re.M)
    if not imports and not used:
        # A few problems' tests do without it.
        return test
    if imports != [NUMPY] or test.count(NUMPY) != 1:
        sys.exit(f"{where}: its tests do not import numpy once, in the one way there is a stand-in for")
    if not used <= NUMPY_NAMES:
        sys.exit(f"{where}: its tests use {sorted(used - NUMPY_NAMES)} of numpy, which has no stand-in")
    return test.replace(NUMPY, STAND_IN)


def read_of(task, name):
    path = task / name
    if not path.is_file():
        sys.exit(f"{path} is not there: make the two sets with convert.py first")
    return path.read_text(encoding="utf-8")


def write_task(root, set_name, from_set, name, test, reference):
    of = root / from_set / name
    task = root / set_name / name
    write(task / "prompt.md", read_of(of, "prompt.md"))
    write(task / "task.json", TASK_JSON)
    write(task / "checker" / "check.py", CHECK)
    write(task / "checker" / "prelude.py", read_of(of / "checker", "prelude.py"))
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
            f"| Release | {source['release']} |",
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


SHARED = [
    "- `checker/check.py` is the same as `humaneval`'s and `mbpp`'s. It runs what is before the answer, the answer and the tests as one program, and passes only if that program ran to its end: see the file.",
    "- The tests are the release's, but for one line. They import numpy, to ask whether a value is an array and whether two values are close, and the image a checker runs in has no numpy. That line is replaced by a class that stands in for the four names the tests use. It says in itself what it does, and where it is not numpy.",
    "- The release gives the tests of each problem as one text, the inputs and what each should give written out in it. Nothing is worked out when a task is made, and no solution is run.",
    "- A task has sixty seconds for all of its tests together, where a task of the first two sets has ten. Sixty seconds is the most EvalPlus gives a task. Within it EvalPlus limits each test by how long its own solution took, and the judge here limits only the whole. Memory is the judge's own 256 MB, where EvalPlus allows 4 GB.",
]


def humaneval_plus(path, root):
    problems = [json.loads(line) for line in gzip.open(path, "rt", encoding="utf-8") if line.strip()]
    made = 0
    for problem in problems:
        number = int(problem["task_id"].split("/")[1])
        if number in HUMANEVAL_LEFT_OUT:
            continue
        made += 1
        name = f"{number:03d}"
        test = tests_of(problem["test"], problem["task_id"]) + f"\n\ncheck({problem['entry_point']})\n"
        reference = clean(problem["prompt"] + problem["canonical_solution"])
        write_task(root, "humaneval-plus", "humaneval", name, test, reference)
    write(root / "humaneval-plus" / "set.json", json.dumps({"image": IMAGE}) + "\n")
    write(
        root / "humaneval-plus" / "SOURCE.md",
        source_md(
            "HumanEval+, as tasks for the lab",
            HUMANEVAL_PLUS,
            f"{made} of the file's {len(problems)}",
            [
                "Made by `../convert_plus.py`, beside `../humaneval`. For each problem:",
                "",
                "- The task has the name of the task of `humaneval` it is: `HumanEval/7` is `humaneval-plus/007`.",
                "- `prompt.md` and `checker/prelude.py` are that task's, byte for byte, and not the release's. The release's prompt is HumanEval's for every problem but 115, where it has an import moved to the top.",
                "- `checker/test.py` is the release's `test`, and then a call of its `check` on the function the problem names.",
                "- The release's own solution, its `prompt` and `canonical_solution` together, is `../reference/humaneval-plus/<number>.py`. It is no part of the task.",
                *SHARED,
                "",
                "## What of the file is not here",
                "",
                *[f"- Problem {number}: {why}." for number, why in sorted(HUMANEVAL_LEFT_OUT.items())],
            ],
        ),
    )
    return made


def mbpp_plus(path, root):
    problems = [json.loads(line) for line in gzip.open(path, "rt", encoding="utf-8") if line.strip()]
    by_id = {int(problem["task_id"]): problem for problem in problems}
    sample = sorted(int(task.name) for task in (root / "mbpp").iterdir() if task.name.isdigit())
    chosen = [task_id for task_id in sample if task_id in by_id and task_id not in MBPP_LEFT_OUT]
    left = [task_id for task_id in sample if task_id not in by_id]
    for task_id in MBPP_LEFT_OUT:
        if task_id not in sample or task_id not in by_id:
            sys.exit(f"problem {task_id} is left out by name, and is not in both the sample and the file")
    for task_id in chosen:
        problem = by_id[task_id]
        name = f"{task_id:04d}"
        test = tests_of(problem["test"], f"MBPP+ {task_id}")
        write_task(root, "mbpp-plus", "mbpp", name, test, clean(problem["code"]))
    write(root / "mbpp-plus" / "set.json", json.dumps({"image": IMAGE}) + "\n")
    write(
        root / "mbpp-plus" / "SOURCE.md",
        source_md(
            "MBPP+, as tasks for the lab",
            MBPP_PLUS,
            f"{len(chosen)}: those of the file's {len(problems)} that are in the lab's sample of MBPP, but for {len(MBPP_LEFT_OUT)}",
            [
                "Made by `../convert_plus.py`, beside `../mbpp`. For each problem:",
                "",
                "- The task has the name of the task of `mbpp` it is: problem 2 is `mbpp-plus/0002`.",
                "- `prompt.md` and `checker/prelude.py` are that task's, byte for byte. So a task here shows the same one test as there, which is MBPP's and not one of the release's.",
                "- `checker/test.py` is the release's `test`. It calls the function by the name MBPP's tests call it.",
                "- The release's own solution, its `code`, is `../reference/mbpp-plus/<task_id>.py`. It is no part of the task.",
                *SHARED,
                "",
                "## What of the sample is not here",
                "",
                f"MBPP+ left out some of MBPP's hand-checked problems. {len(left)} of the sample's {len(sample)} are among them, and have no task here:",
                "",
                ", ".join(str(task_id) for task_id in left),
                "",
                f"And {len(MBPP_LEFT_OUT)} that are in both are no task here, because the release's own solution does not pass the release's tests where this lab runs them:",
                "",
                *[f"- Problem {task_id}: {why}." for task_id, why in sorted(MBPP_LEFT_OUT.items())],
            ],
        ),
    )
    return len(chosen)


def main():
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    humaneval_path, mbpp_path, root = sys.argv[1], sys.argv[2], Path(sys.argv[3])
    for path, source in [(humaneval_path, HUMANEVAL_PLUS), (mbpp_path, MBPP_PLUS)]:
        if sha256(path) != source["sha256"]:
            sys.exit(f"{path} is not the file this was written for: its SHA-256 is {sha256(path)}")
    print("humaneval-plus:", humaneval_plus(humaneval_path, root), "tasks")
    print("mbpp-plus:", mbpp_plus(mbpp_path, root), "tasks")


if __name__ == "__main__":
    main()
