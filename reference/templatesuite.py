#!/usr/bin/env python3
"""Renders templates of upstream's template suite with reference.sh and compares each with its expected/ file the way
upstream's FileTestCase does (TestUtil.removeTxtCopyrightComment, CR/CRLF to LF, a final line break ignored).

Proves the harness: the real FreeMarker 2.3.32 under Keycloak's configuration reproduces upstream's expected output.
Only templates that need no more of TemplateTestCase's data model than `message` qualify, and only those whose
testcases.xml entry sets nothing Keycloak's configuration lacks.

Run: reference/templatesuite.py [name ...]   (default: comment)
"""
import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SUITE = "upstream/src/test/resources/freemarker/test/templatesuite"
MODEL = {"message": "Hello, world!"}  # TemplateTestCase.setUp: dataModel.put("message", "Hello, world!")


def remove_txt_copyright_comment(s):
    if not s.startswith("/*"):
        return s
    end = s.find("*/")
    if end == -1:
        return s
    end += 2
    if end < len(s) and s[end] in "\r\n":
        end += 2 if s[end:end + 2] == "\r\n" else 1
    comment = s[:end]
    return s[end:] if ("copyright" in comment or "Copyright" in comment) else s


def normalize(s):
    return s.replace("\r\n", "\n").replace("\r", "\n")


def main(names):
    cases = [{"dir": f"{SUITE}/templates", "template": f"{n}.ftl", "model": MODEL} for n in names]
    out = subprocess.run([str(ROOT / "reference/reference.sh")], input=json.dumps(cases), capture_output=True,
                         text=True, check=True).stdout
    failed = 0
    for name, result in zip(names, json.loads(out)):
        expected = normalize(remove_txt_copyright_comment(
            (ROOT / SUITE / "expected" / f"{name}.txt").read_text(encoding="utf-8")))
        actual = normalize(result.get("output", ""))
        if actual.endswith("\n") and not expected.endswith("\n"):
            expected += "\n"
        elif not actual.endswith("\n") and expected.endswith("\n"):
            expected = expected[:-1]
        if "error" in result or actual != expected:
            failed += 1
            print(f"DIFFERS {name}: {result.get('error') or repr(actual)}")
        else:
            print(f"equal   {name}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:] or ["comment"]))
