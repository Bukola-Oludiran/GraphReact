"""Checks a draft against what its task itself shows.

The gate is no judge. It is given two things and no others: the task's
text, as the model was given it, and the draft. No file of the task's
is here, so no test the task keeps to itself can be read.

Three things are asked of a draft, in this order, and the first that
fails is what is said of it:

1. It is Python: it parses.
2. It defines the function the task names.
3. It passes every example the task shows.

What is read in the task's text is the blocks of code in it that are
Python:

- A function there that is left to be written is one the task names:
  one that holds a docstring and nothing else but an import, a `pass`
  or `...`.
- An `assert` there is an example, and a function it calls that the
  task's own code does not define is one the task names.
- A `>>>` line in such a function's docstring, with what follows it, is
  an example, read as Python's own doctest reads it, but for two things
  that tasks do and doctest is strict about. What an example gives is
  right if it is the value the task wrote, however the task wrote it:
  `"21"` for `'21'`. And an example with nothing after it, as
  `>>> f(2) == 4`, is a claim: it fails only if it is false.
  A docstring that doctest cannot read shows no example the gate
  reads: that is the task's doing, and no draft is failed for it.
- A line of such a docstring's prose, one that doctest reads as no part
  of an example, is an example too if the whole line is Python of the
  form `f(...) == value`, where `f` is the function the docstring
  belongs to and the line speaks of no name but that function's, the
  task's own and Python's. Other ways of writing it, as `=>` or
  `returns`, are not read.

The task's own code, its asserts aside, is run before the draft, as a
checker runs it. The draft, that code and the examples are one program,
in a process of its own, with no standard input.

The gate gives this check a marker, as the one line of this script's
standard input. It is read before anything of the draft's is run. What
the script found is printed as one line of JSON, and the marker after
it: a check with no marker at its end did not finish.
"""
import ast
import builtins
import doctest
import json
import secrets
import subprocess
import sys

MARKER = sys.stdin.readline().strip()
if not MARKER:
    sys.exit("the gate gave this check no marker")

PROMPT = open("/checker/prompt.md", encoding="utf-8").read()
DRAFT = open("/answer/answer", encoding="utf-8").read()


def say(passed, stage, error="", named=(), examples=0):
    """Print what was found, then the marker, and leave."""
    print(
        json.dumps(
            {
                "passed": passed,
                "stage": stage,
                "error": error,
                "named": sorted(named),
                "examples": examples,
            }
        )
    )
    print(MARKER)
    sys.exit(0)


def blocks_of(text):
    """The blocks of code in a text: what stands between a line of three
    or more backticks and the next such line."""
    blocks, block, fence = [], None, 0
    for line in text.splitlines():
        stripped = line.lstrip(" ")
        ticks = len(stripped) - len(stripped.lstrip("`"))
        indent = len(line) - len(stripped)
        is_fence = ticks >= 3 and indent <= 3
        if block is None:
            if is_fence and "`" not in stripped[ticks:]:
                block, fence = [], ticks
        elif is_fence and ticks >= fence and not stripped[ticks:].strip():
            blocks.append("\n".join(block) + "\n")
            block = None
        else:
            block.append(line)
    return blocks


def only_a_docstring(function):
    """Whether a function is left to be written: it holds a docstring,
    and nothing else but an import, a `pass` or `...`."""
    has_text = False
    for statement in function.body:
        if isinstance(statement, (ast.Pass, ast.Import, ast.ImportFrom)):
            continue
        if isinstance(statement, ast.Expr) and isinstance(statement.value, ast.Constant):
            if isinstance(statement.value.value, str):
                has_text = True
                continue
            if statement.value.value is Ellipsis:
                continue
        return False
    return has_text


def docstring_of(function):
    """The text of a function that is left to be written: the first
    text in its body, which is its docstring unless an import comes
    before it."""
    for statement in function.body:
        if isinstance(statement, ast.Expr) and isinstance(statement.value, ast.Constant):
            if isinstance(statement.value.value, str):
                return statement.value.value
    return ""


def bound_in(tree):
    """The names a module binds at its top: by `def`, `class`, `=` and
    `import`, also inside an `if`, a `try`, a `with` or a loop there. What
    is bound inside a function or a class is not the module's."""
    names = set()

    def walk(statements):
        for node in statements:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                names.add(node.name)
                continue
            if isinstance(node, (ast.Import, ast.ImportFrom)):
                for alias in node.names:
                    names.add((alias.asname or alias.name).split(".")[0])
            elif isinstance(node, ast.Assign):
                for target in node.targets:
                    for name in ast.walk(target):
                        if isinstance(name, ast.Name):
                            names.add(name.id)
            elif isinstance(node, (ast.AnnAssign, ast.AugAssign)):
                if isinstance(node.target, ast.Name):
                    names.add(node.target.id)
            for part in ("body", "orelse", "finalbody"):
                walk(getattr(node, part, []) or [])
            for handler in getattr(node, "handlers", []) or []:
                walk(handler.body)

    walk(tree.body)
    return names


def claims_in(docstring, name, known):
    """The claims a docstring makes in its prose. A claim is a line that
    doctest reads as no part of an example and that is, alone, Python of
    the form `name(...) == value`, speaking of no name but the
    function's, those the task's own code binds and Python's own."""
    claims = []
    for piece in doctest.DocTestParser().parse(docstring):
        if not isinstance(piece, str):
            continue
        for line in piece.splitlines():
            text = line.strip()
            if "==" not in text:
                continue
            try:
                claim = ast.parse(text, mode="eval").body
            except (SyntaxError, ValueError, RecursionError):
                continue
            if not isinstance(claim, ast.Compare) or len(claim.ops) != 1:
                continue
            if not isinstance(claim.ops[0], ast.Eq):
                continue
            call = claim.left
            if not isinstance(call, ast.Call) or not isinstance(call.func, ast.Name):
                continue
            if call.func.id != name:
                continue
            spoken = {node.id for node in ast.walk(claim) if isinstance(node, ast.Name)}
            if all(word in known or hasattr(builtins, word) for word in spoken):
                claims.append(text)
    return claims


def shown_by(prompt):
    """What a task's text shows: its own code to run first, the functions
    it names, the docstrings that hold examples, and the asserts. An
    assert is a pair: the example as the task wrote it, and the Python
    that holds a draft to it. For a claim made in prose the second is
    the first with `assert` before it."""
    own, named, docstrings, asserts = [], set(), [], []
    for block in blocks_of(prompt):
        try:
            tree = ast.parse(block)
        except SyntaxError:
            continue
        kept = [node for node in tree.body if not isinstance(node, ast.Assert)]
        defined = bound_in(ast.Module(body=kept, type_ignores=[]))
        for node in tree.body:
            if isinstance(node, ast.Assert):
                source = ast.get_source_segment(block, node)
                asserts.append((source, source))
                for call in ast.walk(node):
                    if not isinstance(call, ast.Call) or not isinstance(call.func, ast.Name):
                        continue
                    name = call.func.id
                    if name not in defined and not hasattr(builtins, name):
                        named.add(name)
            elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                if only_a_docstring(node):
                    named.add(node.name)
                    docstring = docstring_of(node)
                    try:
                        doctest.DocTestParser().get_examples(docstring)
                    except ValueError:
                        # Python's doctest cannot read it, so it shows
                        # no example the gate reads.
                        continue
                    docstrings.append((node.name, docstring))
                    for claim in claims_in(docstring, node.name, defined | {node.name}):
                        asserts.append((claim, "assert " + claim))
        if kept:
            own.append(ast.unparse(ast.Module(body=kept, type_ignores=[])))
    return own, named, docstrings, asserts


# 1. It parses.
try:
    DRAFT_TREE = ast.parse(DRAFT)
except SyntaxError as error:
    line = (error.text or "").rstrip("\n")
    say(
        False,
        "parse",
        f"The draft is not Python. Line {error.lineno}: {error.msg}"
        + (f"\n    {line.strip()}" if line.strip() else ""),
    )

OWN, NAMED, DOCSTRINGS, ASSERTS = shown_by(PROMPT)

# 2. It defines the function the task names.
DEFINED = bound_in(DRAFT_TREE)
MISSING = sorted(NAMED - DEFINED)
if MISSING:
    wanted = ", ".join(f"`{name}`" for name in MISSING)
    has = ", ".join(f"`{name}`" for name in sorted(DEFINED)) or "nothing"
    say(
        False,
        "define",
        f"The task names {wanted}, and the draft does not define "
        f"{'it' if len(MISSING) == 1 else 'them'}. The draft defines: {has}.",
        named=NAMED,
    )

# 3. It passes every example the task shows.
END = secrets.token_hex(16)
HARNESS = f'''
def __gate_examples():
    import ast, doctest, io, json, sys
    failed = []
    count = 0
    names = globals()

    class AsTheTaskMeansIt(doctest.OutputChecker):
        def check_output(self, want, got, optionflags):
            if super().check_output(want, got, optionflags):
                return True
            if not want.strip():
                # Nothing was written after the example: it is a claim,
                # and fails only if it is false.
                return got.strip() != "False"
            try:
                # The same value, written another way.
                return ast.literal_eval(want.strip()) == ast.literal_eval(got.strip())
            except Exception:
                return False

        def output_difference(self, example, got, optionflags):
            if not example.want.strip() and got.strip() == "False":
                return "The task gives this as true, and with the draft it is false.\\n"
            return super().output_difference(example, got, optionflags)

    for name, docstring in {DOCSTRINGS!r}:
        examples = doctest.DocTestParser().get_examples(docstring)
        if not examples:
            continue
        count += len(examples)
        test = doctest.DocTest(examples, dict(names), name, "<the task>", 0, docstring)
        said = io.StringIO()
        runner = doctest.DocTestRunner(
            checker=AsTheTaskMeansIt(),
            verbose=False,
            optionflags=doctest.ELLIPSIS | doctest.NORMALIZE_WHITESPACE,
        )
        runner.run(test, out=said.write, clear_globs=False)
        if runner.failures:
            failed.append(said.getvalue().strip())
    for shown, source in {ASSERTS!r}:
        count += 1
        tree = ast.parse(source)
        # A module of the standard library that the example speaks of
        # and nothing has imported is imported for it.
        for node in ast.walk(tree):
            if isinstance(node, ast.Attribute) and isinstance(node.value, ast.Name):
                module = node.value.id
                if module not in names and module in sys.stdlib_module_names:
                    names[module] = __import__(module)
        try:
            exec(compile(tree, "<the task>", "exec"), names)
        except AssertionError:
            gave = ""
            test = tree.body[0].test
            if isinstance(test, ast.Compare) and len(test.ops) == 1:
                try:
                    value = eval(compile(ast.Expression(test.left), "<the task>", "eval"), names)
                    gave = " It gave: " + repr(value)[:400]
                except Exception as error:
                    gave = " It raised: " + repr(error)[:400]
            failed.append("This example of the task's does not hold:\\n    " + shown + "\\n" + gave.strip())
        except Exception as error:
            failed.append(
                "This example of the task's raised " + type(error).__name__ + ": " + str(error)[:400]
                + "\\n    " + shown
            )
    print()
    print({END!r} + json.dumps({{"examples": count, "failed": failed}}))


__gate_examples()
'''

if not DOCSTRINGS and not ASSERTS:
    say(True, "passed", named=NAMED)

with open("/tmp/program.py", "w", encoding="utf-8") as program:
    program.write("\n\n".join(OWN + [DRAFT, HARNESS]) + "\n")
ran = subprocess.run(
    [sys.executable, "/tmp/program.py"],
    stdin=subprocess.DEVNULL,
    capture_output=True,
    text=True,
)
found = [line[len(END):] for line in ran.stdout.splitlines() if line.startswith(END)]
if ran.returncode != 0:
    said = (ran.stderr or ran.stdout).strip().splitlines()
    last = said[-1] if said else "it failed and said nothing"
    say(False, "run", f"The draft could not be run with the task's examples: {last}", named=NAMED)
if not found:
    say(
        False,
        "run",
        "The draft ended the program before the task's examples had been tried.",
        named=NAMED,
    )
result = json.loads(found[-1])
if result["failed"]:
    say(
        False,
        "examples",
        "\n\n".join(result["failed"]),
        named=NAMED,
        examples=result["examples"],
    )
say(True, "passed", named=NAMED, examples=result["examples"])
