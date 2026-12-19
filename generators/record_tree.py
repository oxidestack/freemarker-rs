#!/usr/bin/env python3
"""Records the element tree FreeMarker 2.3.32 builds for every template the parse goldens say parses
(tests/golden/{templatesuite,templatesuite_plain,keycloak,parse_errors}.json), after its post-parse cleanup (white-space
stripping, #t/#lt/#rt, dropped and collapsed elements): tests/golden/tree-<suite>.json, keyed as the parse golden.
Each node is [class, beginLine, beginColumn, endLine, endColumn, text, children...] (generators/freemarker/core/
TreeDump.java, run with the real freemarker-2.3.32.jar from reference/target/lib; parsing does not depend on the JVM).
Run from the repository root: python3 generators/record_tree.py"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
LIB = ROOT / "reference/target/lib"
OUT = ROOT / "generators/target/tree"
SUITE = ROOT / "upstream/src/test/resources/freemarker/test/templatesuite/templates"


def read(path):
    return path.read_bytes().decode("utf-8", "replace")


def cases(suite):
    golden = json.loads((ROOT / "tests/golden" / (suite + ".json")).read_text())
    if suite == "parse_errors":
        by_name = {c["name"]: c for c in json.loads((ROOT / "tests/parse_errors.json").read_text())}
        return [(k, by_name[k]) for k in sorted(golden) if "parsed" in golden[k]]
    out = []
    for key in sorted(golden):
        if "parsed" not in golden[key]:
            continue
        if suite == "keycloak":
            path, name = ROOT / "tests/keycloak-themes" / key, pathlib.Path(key).name
        elif suite == "templatesuite":
            path, name = SUITE / key, pathlib.Path(key).name
        else:
            path, name = SUITE / key, key + ".plain"
        out.append((key, {"name": name, "source": read(path)}))
    return out


def main():
    cp = ":".join(str(j) for j in sorted(LIB.glob("*.jar")))
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-cp", cp, "-d", str(OUT), str(ROOT / "generators/freemarker/core/TreeDump.java")],
                   check=True, stderr=subprocess.DEVNULL)
    for suite in ["templatesuite", "templatesuite_plain", "keycloak", "parse_errors"]:
        cs = cases(suite)
        res = subprocess.run(["java", "-cp", str(OUT) + ":" + cp, "freemarker.core.TreeDump"],
                             input=json.dumps([c for _, c in cs]), capture_output=True, text=True, check=True)
        trees = json.loads(res.stdout)
        golden = {k: t for (k, _), t in zip(cs, trees)}
        assert not [k for k, t in golden.items() if isinstance(t, dict)], "a template failed to parse"
        path = ROOT / "tests/golden" / ("tree-" + suite + ".json")
        path.write_text(json.dumps(golden, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n")
        print(f"{suite}: {len(golden)} trees -> {path.relative_to(ROOT)}")


main()
