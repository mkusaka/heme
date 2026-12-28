#!/usr/bin/env python3
"""Compare the original, Blood, and Heme binaries. See benchmarks/README.md."""
import argparse, json, os, platform, shlex, shutil, statistics, subprocess, sys, tempfile, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WARMUP = 1


def capture(cmd, cwd):
    p = subprocess.run(cmd, cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
    return p.returncode, p.stdout


METRICS = {"time_wall_clock": "wall", "time_user": "user", "time_system": "system",
           "memory_peak_resident": "peak_rss", "instructions": "instructions"}


def hyperfine_version(exe):
    out = subprocess.run([exe, "--version"], capture_output=True, text=True).stdout.split()
    if len(out) != 2 or int(out[1].split(".")[0]) < 2:
        raise SystemExit(f"{exe}: hyperfine 2 or later is required, found {' '.join(out) or 'nothing'}")
    return out[1]


def available_metrics(exe):
    """Drops instructions where the machine has no usable hardware counters, as on most virtual machines."""
    probe = subprocess.run([exe, "--shell=none", "--style=none", "--runs=1", "--metrics=instructions", "true"],
                           stdin=subprocess.DEVNULL, capture_output=True)
    return [m for m in METRICS if m != "instructions" or probe.returncode == 0]


def measure(exe, metrics, cmds, cwd, runs):
    """Returns summaries and raw values per command, in seconds, bytes, and instruction counts."""
    out = Path(cwd) / ".hyperfine.json"
    # Failing exit codes are expected (diff, grep); their equality was checked before.
    subprocess.run([exe, "--shell=none", "--ignore-failure", "--style=none", f"--warmup={WARMUP}", f"--runs={runs}",
                    "--metrics=" + ",".join(metrics), f"--export-json={out}", *map(shlex.join, cmds.values())],
                   cwd=cwd, check=True, stdin=subprocess.DEVNULL)
    data = json.loads(out.read_text())
    out.unlink()
    entries = {}
    for key, r in zip(cmds, data["results"]):
        entries[key] = {}
        for metric, name in METRICS.items():
            if metric in r["summary"]:  # instructions need hardware counters
                values = [m[metric]["value"] for m in r["measurements"]]
                entries[key][name] = {**r["summary"][metric], "values": values}
    return entries


def in_turns(exe, metrics, cmds, cwd, runs, rounds):
    """Rounds of a few runs, each beginning with another command. Other work on the machine comes and goes, and must not meet
    all runs of one command and none of another. Returns the values of all rounds, and the summary of their medians."""
    names, whole = list(cmds), {}
    for i in range(rounds):
        order = names[i % len(names):] + names[:i % len(names)]
        for name, entry in measure(exe, metrics, {n: cmds[n] for n in order}, cwd, runs).items():
            for metric, m in entry.items():
                whole.setdefault(name, {}).setdefault(metric, {"values": []})["values"] += m["values"]
    for entry in whole.values():
        for m in entry.values():
            m.update(count=len(m["values"]), median=statistics.median(m["values"]), min=min(m["values"]), max=max(m["values"]))
    return {n: whole[n] for n in names}


def processor():
    """Times compare differently from one processor to the next, so each result names its own."""
    command = ["sysctl", "-n", "machdep.cpu.brand_string"] if sys.platform == "darwin" else ["lscpu"]
    try:
        out = subprocess.run(command, capture_output=True, text=True, env={**os.environ, "LC_ALL": "C"}).stdout
    except FileNotFoundError:
        return "unknown"
    if sys.platform != "darwin":
        out = next((l.split(":", 1)[1] for l in out.splitlines() if l.startswith("Model name:")), "")
    return out.strip() or "unknown"


def normalize(out, mode):
    if mode == "trim":
        return [b" ".join(l.split()) for l in out.splitlines()]
    if mode == "sort":
        return sorted(out.splitlines())
    return out


def version(path):
    try:
        p = subprocess.run([path, "--version"], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=10)
        return (p.stdout or p.stderr).splitlines()[0]
    except (IndexError, subprocess.TimeoutExpired, UnicodeDecodeError):
        return "unknown"


def brief(name, e):
    cpu = e["user"]["median"] + e["system"]["median"]
    text = f"{name} wall {e['wall']['median']*1000:.1f}ms cpu {cpu*1000:.1f}ms rss {e['peak_rss']['max']/2**20:.0f}MiB"
    return text + (f" {e['instructions']['median']/1e6:.0f}Minstr" if "instructions" in e else "")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("tools", nargs="+")
    ap.add_argument("--blood-dir", default=os.environ.get("HEME_BLOOD_BIN"))
    ap.add_argument("--heme-dir", default=ROOT / "target/release")
    ap.add_argument("--runs", type=int, default=10, help="runs of each command, in all rounds together")
    ap.add_argument("--rounds", type=int, default=5, help="how often the commands take turns")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--hyperfine", default=os.environ.get("HYPERFINE", "hyperfine"), help="hyperfine 2 or later")
    a = ap.parse_args()
    if a.rounds < 1 or a.runs % a.rounds:
        ap.error("--runs has to be a multiple of --rounds")
    if not a.blood_dir:
        ap.error("--blood-dir or HEME_BLOOD_BIN is required")
    upstream = tomllib.loads((ROOT / "conformance/upstream.toml").read_text())
    names = {t["binary"]: t["blood"] for t in upstream["tool"]}
    rev = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = bool(subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True).stdout)
    report = {"blood": {k: upstream[k] for k in ("tag", "commit")}, "heme_commit": rev, "heme_dirty": dirty,
              "os": platform.platform(), "machine": platform.machine(), "cpu": processor(), "cpus": os.cpu_count(),
              "load_before": os.getloadavg(), "runs": a.runs, "rounds": a.rounds,
              "hyperfine": hyperfine_version(a.hyperfine), "results": []}
    metrics = available_metrics(a.hyperfine)
    failed = False
    for tool in a.tools:
        spec = tomllib.loads((ROOT / f"benchmarks/workloads/{tool}.toml").read_text())
        with tempfile.TemporaryDirectory(prefix="heme-bench-") as cwd:
            if spec.get("setup"):
                subprocess.run(["/bin/sh", "-ec", spec["setup"]], cwd=cwd, check=True)
            for w in spec["workload"]:
                mode = w.get("compare", "exact")
                if mode not in ("exact", "trim", "sort", "none") or (mode == "none" and not w.get("reason")):
                    raise SystemExit(f"{tool}/{w['name']}: bad compare, or missing reason")
                cmds = {"blood": [str(Path(a.blood_dir).resolve() / names[tool]), *w["args"]],
                        "heme": [str(Path(a.heme_dir).resolve() / tool), *w["args"]]}
                row = {"tool": tool, "workload": w["name"], "compare": mode, "entries": {}}
                if "original" in w:
                    exe = shutil.which(w["original"][0])
                    if exe:
                        cmds = {"original": [exe, *w["original"][1:]], **cmds}
                    else:
                        row["original_missing"] = w["original"][0]
                outs = {k: capture(c, cwd) for k, c in cmds.items()}
                ref = outs["blood"]
                bad = [k for k, (rc, out) in outs.items() if mode != "none" and
                       (rc, normalize(out, mode)) != (ref[0], normalize(ref[1], mode))]
                # 1 is a result for tools such as diff and grep. Anything higher means that the work was not done.
                if ref[0] > 1 and not w.get("exit"):
                    bad = [f"exit code {ref[0]}"]
                if bad == ["original"]:
                    # Versions of the original differ, for example in how sqlite3 prints reals. Heme must match Blood.
                    row["original_differs"] = version(cmds.pop("original")[0])
                    print(f"{tool}/{w['name']}: leaving out the original, whose output differs from blood")
                    bad = []
                if bad:
                    failed = True
                    row["error"] = f"output differs from blood: {', '.join(bad)}"
                    print(f"{tool}/{w['name']}: {row['error']}")
                    report["results"].append(row)
                    continue
                for k, e in in_turns(a.hyperfine, metrics, cmds, cwd, a.runs // a.rounds, a.rounds).items():
                    exe = cmds[k][0]
                    row["entries"][k] = {"version": version(exe), "binary_bytes": os.path.getsize(exe), **e}
                print(f"{tool}/{w['name']}: " + "  ".join(brief(k, e) for k, e in row["entries"].items()), flush=True)
                report["results"].append(row)
    report["load_after"] = os.getloadavg()
    if a.out:
        a.out.write_text(json.dumps(report, indent=1) + "\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
