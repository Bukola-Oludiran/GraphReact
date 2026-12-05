"""Asks the engine once, and prints what it said.

It is run in a container with no network, by Python with nothing
installed. Nothing of Cactus's Python package is used.

    ask.py <engine> <weights> <request.json>

`<engine>` is the engine's shared library, called through its C
interface. A name that ends in `.py` is a stand-in for the engine, for
the lab's tests: a Python file whose `ENGINE` takes the same calls.

`<request.json>` holds `facts`, `tools`, `words`, `max_tokens` and
`threads`. The tools are text, and are handed on as the bytes they are.

The engine is started afresh: the weights are loaded, the threads set,
the facts and the tools read, and the one request asked. Nothing of an
earlier call is there.

One line of JSON is printed. Where the engine answered:

    {"asked": true, "reply": "...", "prefix_tokens": n, "answer_count": n,
     "load_ms": n, "tools_ms": n, "answer_ms": n}

`reply` is the engine's reply as the text it wrote. Where the engine
refused, at `load`, `tools` or `answer`:

    {"asked": false, "step": "...", "returned": n, "error": "...", ...}

The status is 0 in both cases. Any other status is this program failing,
and says nothing of the engine.
"""
import ctypes
import json
import sys
import time

# The most the engine may write of a reply, in bytes.
REPLY_ROOM = 1 << 16


def bound(path):
    """The engine at `path`, with the calls this program makes."""
    if path.endswith(".py"):
        import runpy

        return runpy.run_path(path)["ENGINE"]
    lib = ctypes.CDLL(path)
    text, whole = ctypes.c_char_p, ctypes.c_int
    samples = ctypes.POINTER(ctypes.c_float)
    lib.cactus_load.argtypes, lib.cactus_load.restype = [text, ctypes.c_uint64], whole
    lib.cactus_last_error.argtypes, lib.cactus_last_error.restype = [], text
    lib.cactus_set_threads.argtypes, lib.cactus_set_threads.restype = [whole], None
    lib.cactus_init.argtypes, lib.cactus_init.restype = [text, text, text], whole
    lib.cactus_complete.argtypes = [text, samples, whole, whole, text, whole]
    lib.cactus_complete.restype = whole
    return lib


def millis(since):
    return round((time.monotonic() - since) * 1000)


def main(engine_path, weights_path, request_path):
    with open(request_path, encoding="utf-8") as file:
        request = json.load(file)
    with open(weights_path, "rb") as file:
        weights = file.read()
    engine = bound(engine_path)
    said = {}

    def refused(step, returned):
        error = engine.cactus_last_error() or b""
        line = {
            "asked": False,
            "step": step,
            "returned": returned,
            "error": error.decode("utf-8", "replace"),
        }
        print(json.dumps({**line, **said}, ensure_ascii=False), flush=True)

    began = time.monotonic()
    returned = engine.cactus_load(weights, len(weights))
    said["load_ms"] = millis(began)
    if returned < 0:
        return refused("load", returned)

    engine.cactus_set_threads(int(request["threads"]))
    began = time.monotonic()
    returned = engine.cactus_init(
        request["facts"].encode("utf-8"), request["tools"].encode("utf-8"), None
    )
    said["tools_ms"] = millis(began)
    if returned < 0:
        return refused("tools", returned)
    said["prefix_tokens"] = returned

    room = ctypes.create_string_buffer(REPLY_ROOM)
    began = time.monotonic()
    returned = engine.cactus_complete(
        request["words"].encode("utf-8"), None, 0, int(request["max_tokens"]), room, len(room)
    )
    said["answer_ms"] = millis(began)
    if returned < 0:
        return refused("answer", returned)
    said["answer_count"] = returned

    line = {"asked": True, "reply": room.value.decode("utf-8", "replace")}
    print(json.dumps({**line, **said}, ensure_ascii=False), flush=True)
    return None


if __name__ == "__main__":
    main(*sys.argv[1:4])
