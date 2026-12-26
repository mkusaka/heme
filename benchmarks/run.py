#!/usr/bin/env python3
"""Compare the original, Blood, and Heme binaries. See benchmarks/README.md."""
import argparse, json, os, platform, shutil, statistics, subprocess, sys, tempfile, time, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WARMUP = 2


def capture(cmd, cwd):
    p = subprocess.run(cmd, cwd=cwd, stdin=subprocess.DEVNULL, capture_output=True, timeout=120)
    return p.returncode, p.stdout


def launch(cmd, cwd):
    """Runs cmd once and returns wall, user, and system seconds and the peak RSS in bytes."""
    start = time.perf_counter()
    p = subprocess.Popen(cmd, cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    # wait4 gives a per-child value; RUSAGE_CHILDREN does not.
    _, status, ru = os.wait4(p.pid, 0)
    wall = time.perf_counter() - start
    p.returncode = os.waitstatus_to_exitcode(status)
    return wall, ru.ru_utime, ru.ru_stime, ru.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def stats(times):
    return {"median": statistics.median(times), "mean": statistics.fmean(times),
            "stddev": statistics.stdev(times) if len(times) > 1 else 0.0,
            "min": min(times), "max": max(times), "times": times}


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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("tools", nargs="+")
    ap.add_argument("--blood-dir", default=os.environ.get("HEME_BLOOD_BIN"))
    ap.add_argument("--heme-dir", default=ROOT / "target/release")
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--out", type=Path)
    a = ap.parse_args()
    if not a.blood_dir:
        ap.error("--blood-dir or HEME_BLOOD_BIN is required")
    upstream = tomllib.loads((ROOT / "conformance/upstream.toml").read_text())
    names = {t["binary"]: t["blood"] for t in upstream["tool"]}
    rev = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
    dirty = bool(subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True).stdout)
    report = {"blood": {k: upstream[k] for k in ("tag", "commit")}, "heme_commit": rev, "heme_dirty": dirty,
              "os": platform.platform(), "machine": platform.machine(), "cpus": os.cpu_count(),
              "load_before": os.getloadavg(), "runs": a.runs, "results": []}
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
                if bad:
                    failed = True
                    row["error"] = f"output differs from blood: {', '.join(bad)}"
                    print(f"{tool}/{w['name']}: {row['error']}")
                    report["results"].append(row)
                    continue
                runs = {k: [] for k in cmds}
                # Taking turns spreads changes in the machine's load over all programs.
                for i in range(WARMUP + a.runs):
                    for k, c in cmds.items():
                        sample = launch(c, cwd)
                        if i >= WARMUP:
                            runs[k].append(sample)
                for k, c in cmds.items():
                    wall, user, system, rss = zip(*runs[k])
                    row["entries"][k] = {"version": version(c[0]), "binary_bytes": os.path.getsize(c[0]),
                                         "peak_rss_bytes": max(rss), **stats(wall),
                                         "user": statistics.median(user), "system": statistics.median(system)}
                print(f"{tool}/{w['name']}: " + "  ".join(
                    f"{k} {e['median']*1000:.1f}ms/{e['peak_rss_bytes']/2**20:.0f}MiB" for k, e in row["entries"].items()))
                report["results"].append(row)
    report["load_after"] = os.getloadavg()
    if a.out:
        a.out.write_text(json.dumps(report, indent=1) + "\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
