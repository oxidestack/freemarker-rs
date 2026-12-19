#!/usr/bin/env python3
"""Records what FreeMarker 2.3.32 makes of templates when it only parses them (reference/reference.sh, "parseOnly"),
under Keycloak 26.5.3's configuration: {"parsed": true}, or {"error": "<exception class>: <getMessage()>"}.

Suites (each writes tests/golden/<suite>.json, keyed by template name):
  templatesuite  every .ftl of upstream's src/test/resources/freemarker/test/templatesuite/templates
  templatesuite_plain  the same, named <name>.ftl.plain, so the output format stays undefined
  keycloak       every .ftl under tests/keycloak-themes (Keycloak 26.5.3's themes, copied verbatim)
  parse_errors   the inline cases of tests/parse_errors.json ({"name", "source", optional "settings"} each; the name's
                 extension picks the output format as Keycloak does, "settings" are Configuration settings on top)

Run from the repository root (needs Docker and javac): python3 generators/record_parse.py [suite ...]
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SUITE = "upstream/src/test/resources/freemarker/test/templatesuite/templates"


def run(cases):
    out = subprocess.run([str(ROOT / "reference/reference.sh")], input=json.dumps(cases), capture_output=True,
                         text=True, check=True)
    results = json.loads(out.stdout)
    assert len(results) == len(cases)
    return results


def record_dir(base, files):
    cases = [{"dir": str((base / f.parent).relative_to(ROOT)), "template": f.name, "parseOnly": True} for f in files]
    return {str(f): r for f, r in zip(files, run(cases))}


def main(suites):
    for suite in suites:
        if suite == "templatesuite":
            base = ROOT / SUITE
            files = sorted(p.relative_to(base) for p in base.rglob("*.ftl"))
            golden = record_dir(base, files)
        elif suite == "templatesuite_plain":
            # The same templates under a name that doesn't end with .ftl: Keycloak's configuration then leaves the
            # output format undefined, so the templates using legacy escaping parse too.
            base = ROOT / SUITE
            files = sorted(p.relative_to(base) for p in base.rglob("*.ftl"))
            cases = [{"template": str(f) + ".plain", "source": (base / f).read_bytes().decode("utf-8", "replace"), "parseOnly": True}
                     for f in files]
            golden = {str(f): r for f, r in zip(files, run(cases))}
        elif suite == "keycloak":
            base = ROOT / "tests/keycloak-themes"
            files = sorted(p.relative_to(base) for p in base.rglob("*.ftl"))
            golden = record_dir(base, files)
        elif suite == "parse_errors":
            cases = json.loads((ROOT / "tests/parse_errors.json").read_text())
            names = [c["name"] for c in cases]
            assert len(set(names)) == len(names), "case names must be unique"
            results = run([{"template": c["name"], "source": c["source"], "parseOnly": True,
                             **({"settings": c["settings"]} if "settings" in c else {})} for c in cases])
            golden = dict(zip(names, results))
        else:
            sys.exit("unknown suite " + suite)
        path = ROOT / "tests/golden" / (suite + ".json")
        path.write_text(json.dumps(golden, indent=1, ensure_ascii=False, sort_keys=True) + "\n")
        bad = sum(1 for r in golden.values() if "parsed" not in r)
        print(f"{suite}: {len(golden)} templates, {bad} do not parse -> {path.relative_to(ROOT)}")


main(sys.argv[1:] or ["templatesuite", "templatesuite_plain", "keycloak", "parse_errors"])
