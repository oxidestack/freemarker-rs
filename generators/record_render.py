#!/usr/bin/env python3
"""Records what FreeMarker 2.3.32 renders under Keycloak 26.5.3's configuration (reference/reference.sh):
{"output": "..."} or {"error": "<exception class>: <getMessage()>"} per case.

A suite is tests/render/<suite>.json, an array of cases {"name", "template", "source"?, "dir"?, "model"?,
"settings"?} (the fields of reference/Reference.java, plus a unique "name"); the results go to
tests/golden/render-<suite>.json, keyed by name. tests/render.rs replays every suite in freemarker-rs.

Run from the repository root (needs Docker and javac): python3 generators/record_render.py [suite ...]
(default: every suite under tests/render/)
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def run(cases):
    out = subprocess.run([str(ROOT / "reference/reference.sh")], input=json.dumps(cases), capture_output=True,
                         text=True, check=True)
    results = json.loads(out.stdout)
    assert len(results) == len(cases)
    return results


def main(suites):
    for suite in suites:
        cases = json.loads((ROOT / "tests/render" / (suite + ".json")).read_text())
        names = [c["name"] for c in cases]
        assert len(set(names)) == len(names), f"{suite}: case names must be unique"
        results = run([{k: v for k, v in c.items() if k != "name"} for c in cases])
        golden = dict(zip(names, results))
        path = ROOT / "tests/golden" / ("render-" + suite + ".json")
        path.write_text(json.dumps(golden, indent=1, ensure_ascii=False, sort_keys=True) + "\n")
        bad = sum(1 for r in golden.values() if "output" not in r)
        print(f"{suite}: {len(golden)} cases, {bad} errors -> {path.relative_to(ROOT)}")


main(sys.argv[1:] or sorted(p.stem for p in (ROOT / "tests/render").glob("*.json")))
