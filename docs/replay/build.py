"""Rebuild the offline replay from checked-in Needle results. No model calls."""
import argparse
import hashlib
import json
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1] / "experiments" / "needles"
PAGE = HERE / "index.html"
BEGIN = '<script type="application/json" id="records">'
END = "</script>"


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def indexed(tasks):
    rows = {row["task"]: row for row in tasks}
    require(len(rows) == len(tasks) == 300, "missing or duplicate task")
    return rows


def result(row):
    require(row["finished"], row["task"])
    return {"ok": row["measures"]["passed"], "calls": row["calls"], "failure": row["failure"]}


def dataset():
    credit = json.loads((ROOT / "g-what-if/out/team-credit.json").read_bytes())
    require(credit["rule"] == "team-credit/2", "unexpected comparison rule")
    sources = {}
    for role, folder in [("one_needle", "f-needle3"), ("team", "g-team"),
                         ("router", "g-router"), ("table", "g-specialists")]:
        raw = (ROOT / folder / "out/results.json").read_bytes()
        require("sha256:" + hashlib.sha256(raw).hexdigest() == credit["read"][role]["sha256"],
                "source hash mismatch for " + role)
        sources[role] = json.loads(raw)
    solo = indexed(next(s for s in sources["one_needle"]["stores"] if s["store"] == "tools-60")["tasks"])
    team = indexed(sources["team"]["tasks"])
    lines = (ROOT / "level-1/tasks.jsonl").read_bytes()
    manifest = json.loads((ROOT / "level-1/set.json").read_bytes())
    require(hashlib.sha256(lines).hexdigest() == manifest["tasks_sha256"], "task set hash mismatch")
    tasks = [json.loads(line) for line in lines.splitlines()]
    require(len(tasks) == 300 and {q["name"] for q in tasks} == solo.keys() == team.keys(), "task sets differ")
    rows = []
    for task in tasks:
        name = task["name"]
        a, b = solo[name], team[name]
        require(a["digest"] == b["digest"] and a["kind"] == b["kind"] == task["kind"], name)
        require(b["dispatch"]["task"] == name and (task["right"] is None) == (b["served"] == "unserved"), name)
        rows.append(dict(id=name, words=task["words"], kind=task["kind"], domain=task["domain"],
                         expected=task["right"], also=manifest["also_accepted"].get(name, []),
                         solo=result(a), team=result(b),
                         route=b["dispatch"]["route"], router=b["router"]["calls"],
                         specialist=b["answered_by"], reused=bool(b["specialist"] and
                         b["specialist"]["taken_from_a_record"])))
    # Each alternative has a paired comparison to the solo baseline. Only
    # outcome changes are available per task. Never invent an alternate trace.
    specs = [("one_needle_with_all_60", "solo"), ("the_real_team", "team"),
             ("the_real_router_with_perfect_specialists", "perfect"),
             ("a_team_whose_router_is_one_needle_with_all_60", "reroute")]
    costs = {}
    for key, short in specs:
        score = credit["structures"].get(key)
        if score is None:
            alt = credit["teams_that_were_not_run"][key]
            score = alt["passes"]
            pair = alt["less_one_needle_with_all_60"]
            gains, losses = [set(pair["tasks_only_the_" + x + "_passes"]) for x in ("first", "second")]
            require(not gains & losses and gains | losses <= solo.keys(), key)
            for r in rows:
                r[short] = (r["solo"]["ok"] and r["id"] not in losses) or r["id"] in gains
        def passed(r):
            return r[short]["ok"] if short in ("solo", "team") else r[short]
        require(sum(map(passed, rows)) == score["passes"]["value"], short)
        for kind, by_kind in score["by_kind"].items():
            subset = [r for r in rows if r["kind"] == kind]
            require(len(subset) == by_kind["tasks"] and sum(map(passed, subset)) ==
                    by_kind["passes"]["value"], short + " " + kind)
        cost = credit["cost"][key]
        costs[short] = {k: cost[k]["a_task"]["value"] if k in cost else None
                        for k in ("prefix_tokens", "engine_ms")}
        costs[short]["calls"] = cost["calls"]
        costs[short]["unknown"] = cost.get("calls_with_no_cost_on_record")
    return dict(rows=rows, costs=costs)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    data = json.dumps(dataset(), ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
    original = PAGE.read_text(encoding="utf-8")
    before, payload = original.split(BEGIN)
    _, after = payload.split(END, 1)
    updated = before + BEGIN + data + END + after
    bundle = HERE / "GraphReact-Replay.zip"
    member = "GraphReact-Replay.html"
    if args.check:
        with zipfile.ZipFile(bundle) as z:
            require(z.namelist() == [member] and z.read(member) == updated.encode(),
                    "Download does not match the explorer")
        require(original == updated, "Run python3 docs/replay/build.py to refresh the data")
    else:
        PAGE.write_text(updated, encoding="utf-8")
        with zipfile.ZipFile(bundle, "w") as z:
            z.writestr(zipfile.ZipInfo(member), updated.encode(), compress_type=zipfile.ZIP_DEFLATED)
    print("Verified 300 paired tasks and both calculated alternatives.")


if __name__ == "__main__":
    main()
