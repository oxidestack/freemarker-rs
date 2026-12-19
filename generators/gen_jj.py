#!/usr/bin/env python3
"""Generates src/jj.rs: the token kinds, `tokenImage`, the `jj_la1_*` expected-token masks and the look-ahead
scanners (`jj_3_N`, `jj_3R_*`) of FreeMarker 2.3.32's JavaCC parser, `FMParser`.

The parser is generated from the pinned grammar (upstream/src/main/javacc/FTL.jj) with the JavaCC FreeMarker's build
uses (upstream/ivy.xml: javacc 6.1.2). `--check` compares the generated tables with the compiled parser inside the
real freemarker-2.3.32.jar by reflection (reference/target/lib, filled by reference/reference.sh): jj_la1_0..4, the
number of jj_2_N / jj_3* methods, tokenImage and the token manager's lexical-state tables.
Run from the repository root: python3 generators/gen_jj.py [--check] > src/jj.rs
Regenerating reproduces the committed file byte for byte."""
import hashlib, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAVACC = "https://repo.maven.apache.org/maven2/net/java/dev/javacc/javacc/6.1.2/javacc-6.1.2.jar"
CACHE = os.path.join(ROOT, "generators/target")
GEN = os.path.join(CACHE, "gen")
GRAMMAR = os.path.join(ROOT, "upstream/src/main/javacc/FTL.jj")
JAR = os.path.join(ROOT, "reference/target/lib/org.freemarker.freemarker-2.3.32.jar")


def javacc_jar():
    os.makedirs(CACHE, exist_ok=True)
    jar = os.path.join(CACHE, "javacc-6.1.2.jar")
    if not os.path.exists(jar):
        subprocess.run(["curl", "-sSfL", "-o", jar, JAVACC], check=True)
        sha1 = subprocess.run(["curl", "-sSfL", JAVACC + ".sha1"], check=True, stdout=subprocess.PIPE).stdout.decode().split()[0]
        if hashlib.sha1(open(jar, "rb").read()).hexdigest() != sha1:
            os.remove(jar)
            sys.exit("javacc jar checksum mismatch")
    return jar


def generate_java():
    jar = javacc_jar()
    os.makedirs(GEN, exist_ok=True)
    for f in os.listdir(GEN):
        os.remove(os.path.join(GEN, f))
    subprocess.run(["java", "-cp", jar, "javacc", "-OUTPUT_DIRECTORY=" + GEN, GRAMMAR], check=True,
                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    # build.xml's replacements that matter for compiling the classes next to the jar's package-private ones.
    tm = os.path.join(GEN, "FMParserTokenManager.java")
    open(tm, "w").write(open(tm).read().replace("public class FMParserTokenManager", "class FMParserTokenManager"))
    return open(os.path.join(GEN, "FMParser.java")).read(), open(os.path.join(GEN, "FMParserConstants.java")).read()


def check():
    """Compiles generators/CheckTables.java and runs it against the jar and against the freshly generated classes."""
    if not os.path.exists(JAR):
        sys.exit("%s missing: run reference/reference.sh once" % JAR)
    out = os.path.join(CACHE, "check")
    os.makedirs(os.path.join(out, "gen"), exist_ok=True)
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", out, os.path.join(ROOT, "generators/CheckTables.java")], check=True)
    srcs = [os.path.join(GEN, f) for f in ("FMParser.java", "FMParserConstants.java", "FMParserTokenManager.java",
                                          "Token.java", "SimpleCharStream.java")]
    subprocess.run(["javac", "-nowarn", "-cp", JAR, "-d", os.path.join(out, "gen")] + srcs, check=True,
                   stderr=subprocess.DEVNULL)
    run = lambda cp: subprocess.run(["java", "-cp", cp, "CheckTables"], check=True, stdout=subprocess.PIPE).stdout
    jar_tables = run(out + ":" + JAR)
    gen_tables = run(os.path.join(out, "gen") + ":" + out + ":" + JAR)
    if jar_tables != gen_tables:
        sys.exit("generated parser tables differ from freemarker-2.3.32.jar")
    sys.stderr.write("tables equal to freemarker-2.3.32.jar's\n")


NAMES = {}


def konst(k):
    if k.isdigit():
        return NAMES[int(k)]
    return k


def java_string_to_rust(j):
    inner = j[1:-1]
    chars, i = [], 0
    while i < len(inner):
        c = inner[i]
        if c == "\\":
            n = inner[i + 1]
            if n == "u":
                chars.append(chr(int(inner[i + 2:i + 6], 16)))
                i += 6
                continue
            chars.append({"\\": "\\", '"': '"', "n": "\n", "t": "\t", "r": "\r", "'": "'"}[n])
            i += 2
            continue
        chars.append(c)
        i += 1
    s = "".join(chars)
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t").replace("\r", "\\r") + '"'


def render_scanner(name, body):
    lines = [l.strip() for l in body.split("\n") if l.strip() and l.strip() != "{"]
    out = ["    pub(crate) fn %s(&mut self) -> Scan {" % name]
    depth = 2
    pad = lambda: "    " * depth
    for s in lines:
        if s == "Token xsp;":
            out.append(pad() + "let mut xsp: usize;")
        elif s == "xsp = jj_scanpos;":
            out.append(pad() + "xsp = self.jj_scanpos;")
        elif s == "jj_scanpos = xsp;":
            out.append(pad() + "self.jj_scanpos = xsp;")
        elif s == "while (true) {":
            out.append(pad() + "loop {")
            depth += 1
        elif s == "return false;":
            out.append(pad() + "Ok(false)")
        elif s == "}":
            depth -= 1
            out.append(pad() + "}")
        else:
            m = re.fullmatch(r"if \((jj_3\w+)\(\)\) return true;", s)
            if m:
                out += [pad() + "if self.%s()? {" % m.group(1), pad() + "    return Ok(true);", pad() + "}"]
                continue
            m = re.fullmatch(r"if \(jj_scan_token\((\w+)\)\) return true;", s)
            if m:
                out += [pad() + "if self.jj_scan_token(%s)? {" % konst(m.group(1)), pad() + "    return Ok(true);", pad() + "}"]
                continue
            m = re.fullmatch(r"if \((jj_3\w+)\(\)\) jj_scanpos = xsp;", s)
            if m:
                out += [pad() + "if self.%s()? {" % m.group(1), pad() + "    self.jj_scanpos = xsp;", pad() + "}"]
                continue
            m = re.fullmatch(r"if \(jj_scan_token\((\w+)\)\) jj_scanpos = xsp;", s)
            if m:
                out += [pad() + "if self.jj_scan_token(%s)? {" % konst(m.group(1)), pad() + "    self.jj_scanpos = xsp;", pad() + "}"]
                continue
            m = re.fullmatch(r"if \((jj_3\w+)\(\)\) \{", s)
            if m:
                out.append(pad() + "if self.%s()? {" % m.group(1))
                depth += 1
                continue
            m = re.fullmatch(r"if \(jj_scan_token\((\w+)\)\) \{", s)
            if m:
                out.append(pad() + "if self.jj_scan_token(%s)? {" % konst(m.group(1)))
                depth += 1
                continue
            m = re.fullmatch(r"if \((jj_3\w+)\(\)\) \{ jj_scanpos = xsp; break; \}", s)
            if m:
                out += [pad() + "if self.%s()? {" % m.group(1), pad() + "    self.jj_scanpos = xsp;", pad() + "    break;", pad() + "}"]
                continue
            sys.exit("unconverted scanner line: " + s)
    out.append("    }")
    return out


def main():
    java, consts = generate_java()
    if "--check" in sys.argv:
        check()
    head = consts.split("/** Lexical state. */")[0]
    kinds = [(n, int(v)) for n, v in re.findall(r"int (\w+) = (\d+);", head)]
    for n, v in kinds:
        NAMES.setdefault(v, n)
    images = re.search(r"tokenImage = \{(.*?)\n  \};", consts, re.S).group(1)
    images = [i.strip().rstrip(",") for i in images.strip().split("\n")]
    assert len(images) == 158 and len(kinds) <= len(images), (len(images), len(kinds))
    la1_size = int(re.search(r"jj_la1 = new int\[(\d+)\];", java).group(1))
    tables = {}
    for n in range(5):
        body = re.search(r"jj_la1_%d = new int\[\] \{(.*?)\};" % n, java).group(1)
        tables[n] = [int(x, 16) for x in body.split(",") if x.strip()]
        assert len(tables[n]) == la1_size
    lookaheads = int(re.search(r"jj_2_rtns = new JJCalls\[(\d+)\];", java).group(1))
    start = java.index("private boolean jj_2_1(")
    end = java.index("/** Generated Token Manager. */")
    region = java[start:end]
    scanners = [(m.group(1), m.group(2)) for m in re.finditer(r"private boolean (jj_3\w+)\(\)\n \{\n(.*?)\n  \}\n", region, re.S)]
    assert len(scanners) == len(re.findall(r"private boolean jj_3", region)), len(scanners)
    out = []
    out.append("// @generated by generators/gen_jj.py from upstream/src/main/javacc/FTL.jj (JavaCC 6.1.2, as FreeMarker")
    out.append("// 2.3.32's build generates it; tables checked against freemarker-2.3.32.jar). Do not edit.")
    out.append("//! JavaCC's token kinds, `tokenImage`, expected-token masks (`jj_la1_*`) and look-ahead scanners (`jj_3_N`,")
    out.append("//! `jj_3R_*`) of FreeMarker's `FMParser`, used by [`crate::parser`] exactly where the generated parser uses them.")
    out.append("")
    out.append("#![allow(non_snake_case, unused_mut, unused_assignments, dead_code, clippy::all)]")
    out.append("")
    out.append("use crate::parser::{Parser, Scan};")
    out.append("")
    for name, val in kinds:
        out.append("pub const %s: u16 = %d;" % (name, val))
    out.append("")
    out.append("/// `FMParserConstants.tokenImage`.")
    out.append("pub const TOKEN_IMAGE: [&str; %d] = [" % len(images))
    for i in images:
        out.append("    %s," % java_string_to_rust(i))
    out.append("];")
    out.append("")
    out.append("pub const LA1_SIZE: usize = %d;" % la1_size)
    for n in range(5):
        out.append("pub const LA1_%d: [u32; %d] = [%s];" % (n, la1_size, ", ".join("0x%x" % x for x in tables[n])))
    out.append("")
    out.append("/// The number of `jj_2_N` look-aheads.")
    out.append("pub const LOOKAHEADS: usize = %d;" % lookaheads)
    out.append("")
    out.append("impl Parser<'_> {")
    out.append("    pub(crate) fn jj_3(&mut self, n: usize) -> Scan {")
    out.append("        match n {")
    for i in range(1, lookaheads + 1):
        out.append("            %d => self.jj_3_%d()," % (i, i))
    out.append("            _ => unreachable!(),")
    out.append("        }")
    out.append("    }")
    for name, body in scanners:
        out.append("")
        out.extend(render_scanner(name, body))
    out.append("}")
    sys.stdout.write("\n".join(out) + "\n")


main()
