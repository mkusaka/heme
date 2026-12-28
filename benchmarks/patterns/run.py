#!/usr/bin/env python3
"""Builds the patterns of docs/blood-vs-rust.md in both languages and compares them.

    python3 run.py BLOOD [-n ROUNDS] [-k REGEX] [--cpu x86-64-v3] [--checks off] [--loops]

BLOOD is the compiler of the pinned release (scripts/build-blood.sh DIR leaves it in DIR/toolchain/blood). For every way of writing a
pattern it prints instructions (macOS only) and time for one item, without the start of the program, and each against Blood. The
programs take turns. The Rust programs are built like the tools: one unit, opt-level 3, overflow checks on.

--loops prints the machine code of the innermost loops instead (objdump, or the program that OBJDUMP names)."""
import argparse, ctypes, os, random, re, statistics, subprocess, sys, tempfile, time
HERE = os.path.dirname(os.path.abspath(__file__))
BYTES, WORDS = 1 << 20, 1 << 17
ITEMS = {"count": BYTES, "copy": BYTES, "sum": WORDS, "dot": WORDS, "largest": WORDS, "sorted": WORDS, "find_loop": BYTES, "load4": BYTES // 4, "keys": WORDS, "push": WORDS, "groups": 130_000,
         "short_texts": WORDS, "lines": 20_000, "words": BYTES // 3, "sort_numbers": WORDS, "chars": 640_000, "wide": 21_500}
MAC = sys.platform == "darwin"
libc = ctypes.CDLL(None)


def once(cmd):
    """Seconds and instructions of one run."""
    t = time.perf_counter()
    p = subprocess.Popen(cmd, stderr=subprocess.PIPE)
    text = p.stderr.read()
    os.waitid(os.P_PID, p.pid, os.WEXITED | os.WNOWAIT)
    s, buf = time.perf_counter() - t, (ctypes.c_uint64 * 64)()
    ins = buf[31] if MAC and libc.proc_pid_rusage(p.pid, 4, buf) == 0 else 0
    _, status = os.waitpid(p.pid, 0)
    p.returncode = status
    assert status == 0, cmd
    return s, ins, text


def functions(program):
    """{name: [(address, instruction)]} of the patterns in a program with symbols."""
    out, cur = {}, None
    text = subprocess.run([os.environ.get("OBJDUMP", "objdump"), "-d", "-C", "--no-show-raw-insn", program], capture_output=True, text=True, errors="replace").stdout
    for line in text.splitlines():
        if m := re.match(r"[0-9a-f]+ <(.*)>:$", line):
            n = re.search(r"patterns_patterns\.(\w+)\$|patterns(?:\[\w+\])?::(\w+?)(?:::h[0-9a-f]+)?$", m[1])
            cur = out.setdefault(n[1] or n[2], []) if n else None
        elif cur is not None and (m := re.match(r"\s*([0-9a-f]+):\s+(.*)", line)):
            cur.append((int(m[1], 16), " ".join(re.sub(r"\s*<.*", "", m[2]).split())))
    return out


def innermost(code):
    """The loops without another one inside: from the target of a jump backwards to the jump."""
    at, spans = {a: i for i, (a, _) in enumerate(code)}, []
    for i, (_, ins) in enumerate(code):
        if (m := re.match(r"(?:j\w+|b|b\.\w+|cbn?z|tbn?z)\s(?:.*\s)?(?:0x)?([0-9a-f]+)$", ins)) and at.get(int(m[1], 16), i + 1) <= i:
            spans.append((at[int(m[1], 16)], i))
    return [[ins for _, ins in code[a:b + 1]] for a, b in spans if not any((a, b) != s and a <= s[0] and s[1] <= b for s in spans)]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("blood")
    ap.add_argument("-n", type=int, default=9)
    ap.add_argument("-k", default="")
    ap.add_argument("--cpu")
    ap.add_argument("--checks", default="on", choices=("on", "off"))
    ap.add_argument("--loops", action="store_true")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as d:
        blood, rust = d + "/blood", d + "/rust"
        subprocess.run([os.path.abspath(a.blood), "build", "patterns.main", *(["--symbols"] if a.loops else []), "-o", blood], cwd=HERE + "/blood", check=True, stdout=subprocess.DEVNULL, env={**os.environ, "BLOOD_CACHE_DIR": d + "/cache"})
        subprocess.run(["rustc", "--edition", "2024", "-Copt-level=3", "-Ccodegen-units=1", "-Cpanic=abort", f"-Coverflow-checks={a.checks}", *([f"-Ctarget-cpu={a.cpu}"] if a.cpu else []), HERE + "/patterns.rs", "-o", rust], check=True)
        if a.loops:
            for side, program in (("Blood", blood), ("Rust", rust)):
                for name, code in functions(program).items():
                    if name != "main" and re.search(a.k, name):
                        print(f"{side} {name}: {len(code)} instructions")
                        for loop in innermost(code):
                            print(f"  loop of {len(loop)}", *loop, sep="\n    ")
            return
        ways = re.findall(r'"((\w+)\.\w+)" =>', open(HERE + "/patterns.rs").read())
        print(f"{'':22}{'ins/item':>9}{'ratio':>7}{'ns/item':>10}{'ratio':>7}")
        for name in dict.fromkeys(n for _, n in ways):
            if not re.search(a.k, name):
                continue
            cmds = {"blood": [blood, name], **({"blood find_byte": [blood, "find_std"]} if name == "find_loop" else {}), **{w: [rust, w] for w, n in ways if n == name}}
            runs, texts = {}, set()
            for k, c in cmds.items():
                one = max(once([*c, "20"])[0] - once([*c, "0"])[0], 1e-5) / 20
                runs[k] = int(min(20000, max(20, .15 / one)))
                texts.add(once([*c, "20"])[2])
            assert len(texts) == 1, (name, texts)
            got = {k: [] for k in cmds}
            for _ in range(a.n):
                for k in random.sample(list(cmds), len(cmds)):
                    (s1, i1, _), (s0, i0, _) = once([*cmds[k], str(runs[k])]), once([*cmds[k], "0"])
                    got[k].append(((i1 - i0) / runs[k] / ITEMS[name], (s1 - s0) * 1e9 / runs[k] / ITEMS[name]))
            med = {k: [statistics.median(x) for x in zip(*v)] for k, v in got.items()}
            for k, (i, s) in med.items():
                b = med["blood"]
                print(f"{k if k != 'blood' else name + ' blood':22}{i:9.2f}{i / b[0] if b[0] else 0:7.2f}{s:10.3f}{s / b[1]:7.2f}", flush=True)


if __name__ == "__main__":
    main()
