#!/usr/bin/env python3
"""CPU time, time, peak memory and size of the Grace ports beside Blood and Heme, in turns.

    run.py --blood DIR --heme DIR --grace DIR --launch PROGRAM --out FILE.json TOOL...

DIR of Grace is that of build.sh. PROGRAM is launch.c, built. Two sets of commands: the published workloads of benchmarks/workloads, and those of inputs.py."""
import argparse, json, os, platform, statistics, subprocess, sys, tempfile, tomllib
from pathlib import Path

import inputs

ROOT = Path(__file__).resolve().parents[2]
MAC = sys.platform == "darwin"


def once(launch, cmd, cwd, runs):
    with tempfile.NamedTemporaryFile("r") as f:
        subprocess.run([launch, f.name, str(runs), *cmd], cwd=cwd, check=True)
        return [[int(x) for x in line.split()] for line in f]


def measure(a, programs, args, cwd, ordered):
    outs = {}
    for who, exe in programs.items():
        p = subprocess.run([exe, *args], cwd=cwd, capture_output=True)
        outs[who] = (p.returncode, p.stdout if ordered else sorted(p.stdout.splitlines()))
    slow = once(a.launch, [programs["grace"], *args], cwd, 1)[0][2] > 1_000_000
    names, got = list(programs), {who: [] for who in programs}
    for i in range(5 if slow else 7):
        k = i % len(names)
        for who in names[k:] + names[:k]:
            got[who] += once(a.launch, [programs[who], *args], cwd, 1 if slow else 2)
    values = {who: {"cpu": statistics.median(u + s for u, s, *_ in rows) / 1000, "wall": statistics.median(r[2] for r in rows) / 1000,
                    "rss": statistics.median(r[3] for r in rows) / (1 << 20 if MAC else 1 << 10), "runs": len(rows)} for who, rows in got.items()}
    return values, {who: o == outs["blood"] for who, o in outs.items()}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    for o in ("blood", "heme", "grace", "launch", "out"):
        ap.add_argument(f"--{o}", required=True, type=lambda p: str(Path(p).resolve()))
    ap.add_argument("tools", nargs="+")
    a = ap.parse_args()
    up = {t["binary"]: t["blood"] for t in tomllib.loads((ROOT / "conformance/upstream.toml").read_text())["tool"]}
    results, sizes = [], {}
    with tempfile.TemporaryDirectory(prefix="grace-bench-") as tmp:
        inputs.make(tmp + "/inputs")
        for tool in a.tools:
            programs = {"blood": f"{a.blood}/{up[tool]}", "heme": f"{a.heme}/{tool}", "grace": f"{a.grace}/off/{tool}", "checked": f"{a.grace}/on/{tool}"}
            sizes[tool] = {who: os.path.getsize(p) for who, p in programs.items()}
            spec, cwd = tomllib.loads((ROOT / f"benchmarks/workloads/{tool}.toml").read_text()), f"{tmp}/{tool}"
            os.mkdir(cwd)
            subprocess.run(["/bin/sh", "-ec", spec.get("setup", "")], cwd=cwd, check=True, stdout=subprocess.DEVNULL)
            todo = [("published", w["name"], [str(x) for x in w["args"]], cwd, w.get("compare") != "sort") for w in spec["workload"]]
            todo += [(kind, " ".join(c), c, tmp + "/inputs", True) for kind, all_ in (("known", inputs.KNOWN), ("held", inputs.HELD)) for c in all_.get(tool, [])]
            for kind, name, args, where, ordered in todo:
                values, same = measure(a, programs, args, where, ordered)
                results.append({"tool": tool, "kind": kind, "name": name, "values": values, "same": same})
                b = values["blood"]
                print(f"{kind:9} {tool:6} {name[:50]:50} blood {b['cpu']:7.1f} ms {b['rss']:4.0f} MiB | " + " | ".join(
                    f"{w} {v['cpu'] / b['cpu']:.2f}, {v['rss']:.0f} MiB{'' if same[w] else ' DIFFERS'}" for w, v in values.items() if w != "blood"), flush=True)
    cpu = subprocess.run("lscpu 2>/dev/null | sed -n 's/^Model name: *//p' | head -1 | grep . || sysctl -n machdep.cpu.brand_string", shell=True, capture_output=True, text=True).stdout.strip()
    Path(a.out).write_text(json.dumps({"os": platform.system(), "machine": platform.machine(), "cpu": cpu, "sizes": sizes, "results": results}) + "\n")


if __name__ == "__main__":
    main()
