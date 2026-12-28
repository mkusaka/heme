#!/usr/bin/env python3
"""Turn a result of run.py into benchmarks/RESULTS.md, its charts, and the table and chart in README.md. See benchmarks/README.md."""
import argparse, json, math, re, shutil, statistics, subprocess, sys, tomllib
from pathlib import Path

import charts

ROOT = Path(__file__).resolve().parent.parent
BEGIN, END = "<!-- benchmarks: written by benchmarks/summary.py -->", "<!-- /benchmarks -->"


def value(entry, metric):
    """Medians, because the commands take turns. The least run is an accident: a system under load needs up to half more
    instructions for the same calls, and one quiet moment would decide which program looks better. How threads meet on the cores
    changes their processor time in both directions."""
    if metric == "cpu":
        return statistics.median(u + s for u, s in zip(entry["user"]["values"], entry["system"]["values"]))
    if metric == "binary_bytes":
        return entry.get(metric)
    if metric not in entry:
        return None
    return statistics.median(entry[metric]["values"])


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
    return f"{v / 2**20:.1f}" if metric in ("peak_rss", "binary_bytes") else f"{v * 1000:.1f}"


def save(parts, originals_of=None):
    """Keeps what the charts and tables are made of: every value of every run, without the statistics that follow from them."""
    whole = {k: v for k, v in parts[0].items() if k != "results"}
    whole["load_before"], whole["load_after"] = (max(p[k] for p in parts) for k in ("load_before", "load_after"))
    if originals_of:
        whole["originals"] = originals_of
    whole["results"] = [
        {**r, "entries": {who: {k: {"values": v["values"]} if isinstance(v, dict) else v for k, v in e.items()}
                          for who, e in r["entries"].items()}} for p in parts for r in p["results"]]
    name = re.sub(r"[^a-z0-9]+", "-", system(whole).lower()).strip("-")
    folder = ROOT / "benchmarks/data"
    folder.mkdir(exist_ok=True)
    head = json.dumps({k: v for k, v in whole.items() if k != "results"}, separators=(",", ":"))[:-1]
    rows = ",\n".join(json.dumps(r, separators=(",", ":")) for r in whole["results"])
    (folder / f"{name}.json").write_text(f'{head},"results":[\n{rows}\n]}}\n')


def system(data):
    name, version, *_ = data["os"].split("-")
    cpu = data.get("cpu", data["machine"]).removesuffix(" Processor")
    return f"{name} {version if name == 'macOS' else data['machine']}, {re.sub(r' [0-9]+-Core', '', cpu)}"


def times(files, commit):
    """Results of machines that did nothing else, by machine. All rounds on one machine count as one."""
    found = {}
    for data in (json.loads(p.read_text()) for p in files):
        if data["heme_dirty"] or not same_sources(data["heme_commit"], commit):
            raise SystemExit(f"the times are from {data['heme_commit'][:7]}, which is not the version of the other results")
        if bad := [f"{r['tool']}/{r['workload']}" for r in data["results"] if "error" in r]:
            raise SystemExit("times: output differs: " + ", ".join(bad))
        rows = found.setdefault(system(data), {})
        for r in data["results"]:
            into = rows.setdefault((r["tool"], r["workload"]), {"entries": {}})["entries"]
            for who, entry in r["entries"].items():
                for m in ("user", "system", "wall"):
                    into.setdefault(who, {}).setdefault(m, {"values": []})["values"] += entry[m]["values"]
    return dict(sorted(found.items()))


def sizes(rows):
    """The files that were measured: a size is one number for each tool, whatever the workload."""
    e = rows[0]["entries"]
    return f"{amount(e['heme'], 'binary_bytes')} MiB, Blood {amount(e['blood'], 'binary_bytes')} MiB"


def draw(tools, names, data, clocks, timed):
    """One chart of all tools for the README, and one for each tool with its workloads."""
    folder = ROOT / "benchmarks/charts"
    folder.mkdir(exist_ok=True)
    own = {(r["tool"], r["workload"]): r for rows in tools.values() for r in rows}
    panels = [("Instructions", "instructions", "M", own), ("Peak memory", "peak_rss", "MiB", own)]
    if timed:
        panels.insert(1, ("CPU time", "cpu", "ms", own))
    elif clocks:
        # The chart has room for one. Both architectures of the tables run Linux, and ARM64 is that of the other panels.
        machine = min(clocks, key=lambda m: "aarch64" not in m)
        panels.insert(1, ("CPU time", "cpu", "ms", clocks[machine]))
    footer = [f"Heme {data['heme_commit'][:7]}, Blood {data['blood']['tag']}. {system(data)}" + ("" if timed or not clocks else f"; CPU time: {machine}")]

    def pair(row, metric, unit):
        if not row or ratio(row, metric, "blood") is None:
            return None
        heme, blood = row["entries"]["heme"], row["entries"]["blood"]
        return charts.Pair(value(heme, metric), value(blood, metric), f"{amount(heme, metric)} {unit}", f"{amount(blood, metric)} {unit}")

    overview, size = [], ("Binary size", "binary_bytes", "MiB", own)
    for n, measured in tools.items():
        keys = [(n, r["workload"]) for r in measured]
        each = [(k[1], [pair(rows.get(k), metric, unit) for _, metric, unit, rows in panels]) for k in keys]
        (folder / f"{n}.svg").write_text(charts.chart(n, f"Lower is better. Binary: {sizes(measured)}", (n, names[n]), [p[0] for p in panels], each, footer))
        means = [[x for k in keys if (x := ratio(rows.get(k, {"entries": {}}), metric, "blood"))] for _, metric, _, rows in [*panels, size]]
        overview.append((n, [charts.Pair(mean(m), 1.0, number(mean(m)), "1") if m else None for m in means]))
    overview.sort(key=lambda r: r[1][0].heme)
    (folder / "overview.svg").write_text(charts.chart(
        "Heme", f"{len(overview)} tools, each the mean of its workloads. Blood = 1, lower is better", ("Heme", "Blood"),
        [p[0] for p in [*panels, size]], overview, footer))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("result", type=Path, nargs="+", help="several, if the tools were measured apart")
    ap.add_argument("--save", action="store_true", help="also write the measured values to benchmarks/data, to draw the charts again")
    ap.add_argument("--times", type=Path, nargs="+", default=[], help="results of machines that did nothing else, for the times")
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

    compared = data.get("originals") or {n: originals(n, rows) for n, rows in tools.items()}
    clocks = times(a.times, data["heme_commit"])
    if a.save:
        data.pop("originals", None)
        save([data], compared)
        machines = {}
        for p in (json.loads(f.read_text()) for f in a.times):
            # `times` has made sure that the sources are the same. The commit of a branch may be gone tomorrow.
            machines.setdefault(system(p), []).append({**p, "heme_commit": data["heme_commit"]})
        for of_one in machines.values():
            save(of_one)
    draw(tools, names, data, clocks, timed)

    def clocked(rows, n):
        return [rows.get((n, r["workload"]), {"entries": {}}) for r in tools[n]]

    table = ["| Tool | Blood | Workloads | " + " | ".join([m[1] for m in metrics] + [f"CPU time, {m}" for m in clocks]) + " | Binary size | Original | Instructions against it |",
             "|---|---|---|" + "---|" * (len(metrics) + len(clocks)) + "---|---|---|"]
    for n, rows in tools.items():
        table.append(f"| {n} | {names[n]} | {len(rows)} | " + " | ".join(
            [cell(rows, m) for m, _ in metrics] + [cell(clocked(c, n), "cpu") for c in clocks.values()])
                     + f" | {cell(rows, 'binary_bytes', spread=False)} | {compared[n]} | {cell(rows, 'instructions', 'original')} |")
    every = [[mean([x for x in (ratio(r, m, "blood") for r in rows) if x]) for rows in tools.values()] for m, _ in metrics]
    every += [[mean(x) for n in tools if (x := [y for r in clocked(c, n) if (y := ratio(r, "cpu", "blood"))])] for c in clocks.values()]
    every.append([ratio(rows[0], "binary_bytes", "blood") for rows in tools.values()])
    table.append("| **Median of the tools** | | | " + " | ".join(f"**{number(statistics.median(e))}**" for e in every) + " | | |")
    time = "" if timed else (f" The machine was busy (load {load:.0f}), so it gives no times: instructions and memory "
                             "depend little on other work, times do.")
    if clocks:
        time += (" CPU time is that of the user and the system together, the median of "
                 f"{min(len(e['wall']['values']) for c in clocks.values() for r in c.values() for e in r['entries'].values())} runs, on virtual "
                 "machines of GitHub Actions. They share their processors with others, so a few percent mean nothing.")
    intro = (f"Heme divided by Blood: below 1 Heme needs less. Each number is the geometric mean over the workloads of a tool, from the medians of all runs, "
             f"with the smallest and the largest in parentheses. The last column divides by the original command, as "
             f"it is installed on this machine, for the workloads that have one. Binary size is that of the file as each build leaves it.{time}\n\nMeasured on {where}. Every workload is in "
             "[benchmarks/RESULTS.md](benchmarks/RESULTS.md).")
    readme = ROOT / "README.md"
    text = readme.read_text()
    if text.count(BEGIN) != 1 or text.count(END) != 1:
        raise SystemExit("README.md has no place for the table")
    head, rest = text.split(BEGIN)
    readme.write_text(head + "\n".join([
        BEGIN, "![Instructions, peak memory, binary size and, where measured, CPU time of each tool, Heme beside Blood. The table below has the numbers.]"
        "(benchmarks/charts/overview.svg)", "", intro, "", *table, END]) + rest.split(END)[1])

    out = ["# Results", "", "Written by `summary.py`. See [README.md](README.md) for how to measure.", "",
           f"Measured on {where}.{time}", "",
           "All numbers are medians. Instructions are in millions, peak memory is in MiB."
           + (" CPU time is in milliseconds, user and system." if timed else "")
           + " `-`: no counterpart, or its output differs."]
    for n, rows in tools.items():
        out += ["", f"## {n}", "", f"![{n} beside {names[n]}. The table below has the numbers.](charts/{n}.svg)", "", "| Workload | " + " | ".join(
            f"{t}: original | Blood | Heme | Heme / Blood" for _, t in metrics) + "".join(
            f" | CPU ms, {m}: Blood | Heme | Heme / Blood" for m in clocks) + " |", "|---|" + "---:|" * (4 * len(metrics) + 3 * len(clocks))]
        for r in rows:
            e = r["entries"]
            out.append(f"| `{r['workload']}` | " + " | ".join(
                " | ".join([*(amount(e.get(k), m) for k in ("original", "blood", "heme")), number(x) if (x := ratio(r, m, "blood")) else "-"])
                for m, _ in metrics) + "".join(
                f" | {amount(x['entries'].get('blood'), 'cpu')} | {amount(x['entries'].get('heme'), 'cpu')} | "
                + (number(y) if (y := ratio(x, "cpu", "blood")) else "-")
                for c in clocks.values() for x in [c.get((n, r["workload"]), {"entries": {}})]) + " |")
        out += ["", f"Binary: {sizes(rows)}."]
        if (used := compared[n]) != "-":
            out += ["", f"Original: {used}."]
    (ROOT / "benchmarks/RESULTS.md").write_text("\n".join(out) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
