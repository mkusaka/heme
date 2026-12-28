#!/usr/bin/env python3
"""Turn a result of run.py into benchmarks/RESULTS.md, its charts, and the table and chart in README.md. See benchmarks/README.md."""
import argparse, json, math, re, shutil, statistics, subprocess, sys, tomllib
from pathlib import Path

import charts

ROOT = Path(__file__).resolve().parent.parent
BEGIN, END = "<!-- benchmarks: written by benchmarks/summary.py -->", "<!-- /benchmarks -->"


def value(entry, metric):
    """Other work on the machine only adds instructions and time, so the smallest run is the closest to the truth."""
    if metric == "cpu":
        return min(u + s for u, s in zip(entry["user"]["values"], entry["system"]["values"]))
    if metric not in entry:
        return None
    return entry[metric]["median"] if metric == "peak_rss" else min(entry[metric]["values"])


def ratio(row, metric, base):
    a, b = (row["entries"].get(k) for k in ("heme", base))
    a, b = (value(e, metric) if e else None for e in (a, b))
    return a / b if a and b else None


def mean(ratios):
    return math.exp(sum(map(math.log, ratios)) / len(ratios))


def number(x):
    return f"{x:.2f}" if x >= 0.095 else f"{x:.2g}"


def same_sources(a, b):
    paths = ["crates", "Cargo.toml", "Cargo.lock"]
    return a == b or subprocess.run(["/usr/bin/git", "diff", "--quiet", a, b, "--", *paths], cwd=ROOT).returncode == 0


def originals(tool, rows):
    """The commands that were compared, with the version if they tell one. Run this on the machine that measured."""
    spec = tomllib.loads((ROOT / f"benchmarks/workloads/{tool}.toml").read_text())["workload"]
    commands = {w["name"]: w["original"] for w in spec if "original" in w}
    found = {}
    for r in rows:
        if e := r["entries"].get("original"):
            words = [w for part in commands[r["workload"]] for w in part.split()]
            name = next(w for w in words if w not in ("sh", "env", "-c", "exec") and "=" not in w)
            told = words[0] == name and re.search(r"(?<![\w.])\d+(\.\d+)+", e["version"])
            of_macos = sys.platform == "darwin" and (shutil.which(name) or "").startswith(("/usr/bin/", "/sbin/", "/bin/"))
            found[name] = f"{name} of macOS" if of_macos else f"{name} {told[0]}" if told else name
    return ", ".join(found.values()) or "-"


def cell(rows, metric, base="blood", spread=True):
    r = [x for x in (ratio(row, metric, base) for row in rows) if x]
    if not r:
        return "-"
    return number(mean(r)) + (f" ({number(min(r))} to {number(max(r))})" if spread and len(r) > 1 else "")


def amount(entry, metric):
    v = value(entry, metric) if entry else None
    if v is None:
        return "-"
    if metric == "instructions":
        return f"{v / 1e6:,.1f}"
    return f"{v / 2**20:.1f}" if metric == "peak_rss" else f"{v * 1000:.1f}"


def draw(tools, names, data, metric):
    """One chart of all tools for the README, and one for each tool with its workloads."""
    folder = ROOT / "benchmarks/charts"
    folder.mkdir(exist_ok=True)
    system, version, *_ = data["os"].split("-")
    made = f"{system} {version} {data['machine']}, {data['cpus']} cores, Heme {data['heme_commit'][:7]}, Blood {data['blood']['tag']}"
    versions = ("Heme", "Blood")
    unit, what = {"instructions": ("M", "Instructions (millions)"), "cpu": ("ms", "CPU time")}[metric]

    def labels(e):
        return f"{amount(e, metric)} {unit} \u00b7 {amount(e, 'peak_rss')} MiB"

    rows = []
    for n, measured in tools.items():
        work, memory = (mean([x for x in (ratio(r, m, "blood") for r in measured) if x]) for m in (metric, "peak_rss"))
        rows.append(charts.Row(n, f"{len(measured)} workloads", work, 1.0, f"{work:.2f} \u00b7 memory {memory:.2f}", "1 \u00b7 memory 1"))
        each = [charts.Row(r["workload"], "", value(r["entries"]["heme"], metric), value(r["entries"]["blood"], metric),
                           labels(r["entries"]["heme"]), labels(r["entries"]["blood"])) for r in measured]
        (folder / f"{n}.svg").write_text(charts.chart(n, f"Bars: {what[0].lower() + what[1:] if metric == 'instructions' else what}, with peak memory. Lower is better", (n, names[n]), each, made))
    rows.sort(key=lambda r: r.heme)
    title = {"instructions": "Instructions", "cpu": "CPU time"}[metric]
    (folder / "overview.svg").write_text(charts.chart(
        "Heme", f"Bars: {title if metric == 'cpu' else title.lower()} of {len(rows)} tools, Blood = 1. Lower is better", versions, rows,
        f"Geometric mean over the workloads. {made}", columns=2))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("result", type=Path, nargs="+", help="several, if the tools were measured apart")
    a = ap.parse_args()
    parts = [json.loads(p.read_text()) for p in a.result]
    data = parts[0]
    for p in parts[1:]:
        if any(p[k] != data[k] for k in ("blood", "os", "cpus", "runs")) or not same_sources(p["heme_commit"], data["heme_commit"]):
            raise SystemExit("the results are not from the same version, machine and number of runs")
        data["heme_dirty"] |= p["heme_dirty"]
        data["results"] += p["results"]
        for k in ("load_before", "load_after"):
            data[k] = max(data[k], p[k])
    if bad := [f"{r['tool']}/{r['workload']}" for r in data["results"] if "error" in r]:
        raise SystemExit("not measured, output differs: " + ", ".join(bad))
    if data["heme_dirty"]:
        raise SystemExit("measured with uncommitted changes")
    names = {t["binary"]: t["blood"] for t in tomllib.loads((ROOT / "conformance/upstream.toml").read_text())["tool"]}
    tools = {n: rows for n in names if (rows := [r for r in data["results"] if r["tool"] == n])}
    if missing := names.keys() - tools.keys():
        raise SystemExit("no result for " + ", ".join(sorted(missing)))
    load = max(data["load_before"][0], data["load_after"][0])
    timed = load < data["cpus"] / 4
    metrics = [("instructions", "Instructions"), ("peak_rss", "Peak memory")] + ([("cpu", "CPU time")] if timed else [])
    where = (f"{data['os']}, {data['cpus']} cores, {data['runs']} runs for each command, Heme at commit "
             f"`{data['heme_commit'][:7]}`, Blood {data['blood']['tag']}")

    drawn = "cpu" if timed else "instructions"
    draw(tools, names, data, drawn)
    table = ["| Tool | Blood | Workloads | " + " | ".join(m[1] for m in metrics) + " | Original | Instructions against it |",
             "|---|---|---|" + "---|" * len(metrics) + "---|---|"]
    for n, rows in tools.items():
        table.append(f"| {n} | {names[n]} | {len(rows)} | " + " | ".join(cell(rows, m) for m, _ in metrics)
                     + f" | {originals(n, rows)} | {cell(rows, 'instructions', 'original')} |")
    every = [[mean([x for x in (ratio(r, m, "blood") for r in rows) if x]) for rows in tools.values()] for m, _ in metrics]
    table.append("| **Median of the tools** | | | " + " | ".join(f"**{number(statistics.median(e))}**" for e in every) + " | | |")
    time = ("" if timed else f" The machine was busy (load {load:.0f}), so there are no times: instructions and memory "
            "depend little on other work, times do.")
    intro = (f"Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, "
             f"with the smallest and the largest in parentheses. The last column divides by the original command, as "
             f"it is installed on this machine, for the workloads that have one.{time}\n\nMeasured on {where}. Every workload is in "
             "[benchmarks/RESULTS.md](benchmarks/RESULTS.md).")
    readme = ROOT / "README.md"
    text = readme.read_text()
    if text.count(BEGIN) != 1 or text.count(END) != 1:
        raise SystemExit("README.md has no place for the table")
    head, rest = text.split(BEGIN)
    readme.write_text(head + "\n".join([
        BEGIN, f"![{'CPU time' if timed else 'Instructions'} of each tool, Heme beside Blood. The table below has the numbers.]"
        "(benchmarks/charts/overview.svg)", "", intro, "", *table, END]) + rest.split(END)[1])

    out = ["# Results", "", "Written by `summary.py`. See [README.md](README.md) for how to measure.", "",
           f"Measured on {where}.{time}", "",
           "Instructions are in millions, the smallest of all runs. Peak memory is in MiB, the median."
           + (" CPU time is in milliseconds, user and system, the smallest." if timed else "")
           + " `-`: no counterpart, or its output differs."]
    for n, rows in tools.items():
        out += ["", f"## {n}", "", f"![{n} beside {names[n]}. The table below has the numbers.](charts/{n}.svg)", "", "| Workload | " + " | ".join(
            f"{t}: original | Blood | Heme | Heme / Blood" for _, t in metrics) + " |", "|---|" + "---:|" * 4 * len(metrics)]
        for r in rows:
            e = r["entries"]
            out.append(f"| `{r['workload']}` | " + " | ".join(
                " | ".join([*(amount(e.get(k), m) for k in ("original", "blood", "heme")), number(x) if (x := ratio(r, m, "blood")) else "-"])
                for m, _ in metrics) + " |")
        if (used := originals(n, rows)) != "-":
            out += ["", f"Original: {used}."]
    (ROOT / "benchmarks/RESULTS.md").write_text("\n".join(out) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
