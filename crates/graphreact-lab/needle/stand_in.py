"""A stand-in for the engine, for the lab's tests. There is no model in it.

`ask.py` loads this file where it would load the engine's library, and
calls `ENGINE` as it would call the library. What comes back is a fixed
function of what was given, so the same request always gets the same
reply, byte for byte.

It loads only a file that begins `stand-in weights`.

Its rule for a request:

- The tool is the one whose name has the largest share of its words in
  the request, the first such in the list. With no word of any tool's
  name in the request, no call is made.
- An argument with options takes the first option whose words are all in
  the request. A whole number takes the first number in the request. A
  text takes the first words in double quotes.
- A call that lacks an argument is withheld, as the engine withholds a
  call whose required value the request never states.
- The confidence is the share of the tool's name that was found.

A request that begins `stand-in:` is told what to do instead:

- `stand-in: refuse`: the answer is refused, as the engine refuses.
- `stand-in: sleep 30`: nothing for so many seconds, and then no call.
- `stand-in: say <text>`: the reply is exactly that text.
- `stand-in: crash`: the program asking fails.
- `stand-in: echo`: no call, and the reasoning says what was given: the
  facts, the threads, the most tokens and how many tools.
"""
import json
import re
import time


def words_of(text):
    return set(re.findall(r"[a-z0-9]+", text.lower()))


def envelope(calls, withheld, reasoning, confidence, rules):
    return {
        "type": "call",
        "success": True,
        "error": None,
        "error_code": None,
        "reason": None,
        "function_calls": calls,
        "suppressed_calls": withheld,
        "reasoning": reasoning,
        "confidence": confidence,
        "prefill_tps": 100.0,
        "decode_tps": 50.0,
        "peak_ram_mb": 12.5,
        "validation": {"ungrounded": [], "negation": False, "rules": rules},
    }


class StandIn:
    def __init__(self):
        self.error = b""
        self.facts = ""
        self.tools = []
        self.threads = 0

    def cactus_last_error(self):
        return self.error

    def cactus_set_threads(self, threads):
        self.threads = threads

    def cactus_load(self, data, size):
        if size != len(data) or not data.startswith(b"stand-in weights"):
            self.error = b"this is no file the stand-in loads"
            return -1
        return 0

    def cactus_init(self, facts, tools, _schema):
        try:
            self.tools = json.loads(tools)
        except ValueError:
            self.tools = None
        if not isinstance(self.tools, list):
            self.error = b"the tools are not a JSON array"
            return -2
        self.facts = facts.decode("utf-8")
        return (len(facts) + len(tools)) // 4

    def cactus_complete(self, words, _samples, _count, max_tokens, room, size):
        words = words.decode("utf-8")
        told = words[len("stand-in:"):].strip() if words.startswith("stand-in:") else None
        if told == "refuse":
            self.error = b"the stand-in was told to refuse"
            return -3
        if told == "crash":
            raise RuntimeError("the stand-in was told to crash")
        if told is not None and told.startswith("say "):
            raw = told[len("say "):]
        elif told is not None and told.startswith("sleep "):
            time.sleep(float(told[len("sleep "):]))
            raw = None
        elif told == "echo":
            given = f"facts={self.facts}; threads={self.threads}; max_tokens={max_tokens}; tools={len(self.tools)}"
            raw = json.dumps(envelope([], [], given, 0.05, []), separators=(",", ":"))
        else:
            raw = None
        if raw is None:
            raw = json.dumps(self.answer("" if told else words), separators=(",", ":"))
        room.value = raw.encode("utf-8")[: size - 1]
        return len(raw) // 4

    def answer(self, words):
        said = words_of(words)
        best, share = None, 0.0
        for tool in self.tools:
            parts = set(tool["name"].split("_"))
            found = len(parts & said) / len(parts)
            if found > share:
                best, share = tool, found
        if best is None:
            return envelope([], [], "no word of the request names a tool", 0.05, [])
        numbers = re.findall(r"\d+", words)
        quoted = re.findall(r'"([^"]*)"', words)
        arguments, lacking = {}, []
        for name, schema in best.get("parameters", {}).get("properties", {}).items():
            if "enum" in schema:
                fitting = [option for option in schema["enum"] if words_of(option) <= said]
                value = fitting[0] if fitting else None
            elif schema.get("type") == "integer":
                value = int(numbers[0]) if numbers else None
            else:
                value = quoted[0] if quoted else None
            if value is None:
                lacking.append(name)
            else:
                arguments[name] = value
        call = {"name": best["name"], "arguments": arguments}
        reasoning = f"the words of `{best['name']}` are in the request"
        if lacking:
            return envelope([], [call], reasoning, round(share, 4), ["missing required"])
        return envelope([call], [], reasoning, round(share, 4), [])


ENGINE = StandIn()
