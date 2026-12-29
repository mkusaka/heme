#!/usr/bin/env python3
"""Tables and the chart of the Grace ports from the results of run.py.

    summary.py FILE.json...     puts results together by machine into data/, then writes ../RESULTS.md and ../chart.svg from data/
    summary.py                  writes both again from data/"""
import collections, json, math, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "benchmarks"))
import charts

SYSTEMS = {"macos-arm64": "macOS ARM64", "linux-aarch64": "Linux ARM64", "linux-x86_64": "Linux x86-64"}
GRACE = "#2f6fbf"
KINDS = ("published", "known", "held")


def merge(files):
    found = collections.defaultdict(lambda: {"cpus": [], "sizes": {}, "results": []})
    for f in files:
        j = json.loads(Path(f).read_text())
        d = found[f"{'macos' if j['os'] == 'Darwin' else 'linux'}-{j['machine']}"]
        d["cpus"] += [j["cpu"]] if j["cpu"] not in d["cpus"] else []
        d["sizes"] |= j["sizes"]
        for r in j["results"]:
            r["values"] = {w: {k: round(x, 2) for k, x in v.items()} for w, v in r["values"].items()}
        d["results"] += j["results"]
    (HERE / "data").mkdir(exist_ok=True)
    for name, d in found.items():
        head = json.dumps({"cpus": d["cpus"], "sizes": d["sizes"]}, separators=(",", ":"))[:-1]
        rows = ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in sorted(d["results"], key=lambda r: (r["tool"], KINDS.index(r["kind"]))))
        (HERE / "data" / f"{name}.json").write_text(f'{head},"results":[\n{rows}\n]}}\n')


def mean(xs):
    return math.exp(sum(math.log(max(x, 1e-3)) for x in xs) / len(xs)) if xs else None


def ratios(rows, tool, kind, who, metric):
    """Against Blood. What a port refuses to do is not a time."""
    return [r["values"][who][metric] / r["values"]["blood"][metric] for r in rows if r["tool"] == tool and r["kind"] == kind and all(r["same"].values())]


def number(x):
    return "" if x is None else f"{x:.2f}" if x < 9.95 else f"{x:.1f}"


def cell(xs):
    return f"{number(mean(xs))} ({number(min(xs))} to {number(max(xs))})" if len(xs) > 1 else number(mean(xs))


def chart(d, tools):
    """Three bars for each tool and measure, each group with its own scale."""
    c, rows = charts, d["results"]
    panels = [("CPU time, published", "published", "cpu"), ("CPU time, held back", "held", "cpu"), ("Peak memory, published", "published", "rss"), ("Binary size", None, None)]
    width, gap, pitch, bar, head = 1040, 36, 88, 17, 178
    plot = (width - 2 * c.EDGE - gap * 3) / 4
    height = head + len(tools) * pitch + 70
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img" aria-label="CPU time, peak memory and binary size of {len(tools)} tools '
           f'in Rust and in Grace, relative to Blood. The tables of RESULTS.md have the numbers.">', f'<rect width="{width}" height="{height}" fill="{c.PAPER}"/>',
           c.text(c.EDGE - 2, 92, f'<tspan fill="{GRACE}">Grace</tspan><tspan dx="16">Rust</tspan><tspan fill="{c.BLOOD}" dx="16">Blood</tspan>', 60, weight=800),
           c.text(c.EDGE, 128, f"The same {len(tools)} tools, each the mean of its workloads. Blood = 1, lower is better", 15, c.MUTED),
           c.text(width - c.EDGE, 128, "".join(f'<tspan font-size="20" fill="{col}" dx="{dx}">\u25a0</tspan><tspan dx="6">{n}</tspan>' for n, col, dx in (("Grace", GRACE, 0), ("Rust (Heme)", c.HEME, 18), ("Blood", c.BLOOD, 18))),
                  14, weight=600, anchor="end")]
    lefts = [c.EDGE + i * (plot + gap) for i in range(4)]
    out += [c.text(x, 168, name, 13, c.MUTED, c.MONO, 600) for x, (name, *_) in zip(lefts, panels)]
    for i, tool in enumerate(tools):
        y = head + 24 + i * pitch
        for x, (_, kind, metric) in zip(lefts, panels):
            s = d["sizes"][tool]
            pair = [mean(ratios(rows, tool, kind, w, metric)) if kind else s[w] / s["blood"] for w in ("grace", "heme")]
            out.append(c.text(x, y - 6, tool, 15, weight=700))
            if pair[0] is None:
                out.append(c.text(x, y + 13, "not measured", 12, c.MUTED))
                continue
            top = max(*pair, 1)
            for k, (v, color) in enumerate(((pair[0], GRACE), (pair[1], c.HEME), (1, c.BLOOD))):
                out.append(c.bar(x, y + k * (bar + 2), plot * v / top, color, number(v) if k < 2 else "1").replace(f'height="{c.BAR}"', f'height="{bar}"'))
    out.append(c.text(c.EDGE, height - 26, f"Grace 0.2.12 without overflow checks, Heme b40adaf, Blood v0.0.25. macOS, {d['cpus'][0]}, GitHub Actions", 12, c.MUTED, c.MONO))
    return "\n".join(out) + "\n</svg>\n"


def main():
    if sys.argv[1:]:
        merge(sys.argv[1:])
    data = {k: json.loads(p.read_text()) for k in SYSTEMS if (p := HERE / f"data/{k}.json").exists()}
    first = data["macos-arm64"]
    tools = sorted(first["sizes"], key=lambda t: mean(ratios(first["results"], t, "published", "grace", "cpu")))
    (HERE.parent / "chart.svg").write_text(chart(first, tools))
    out = ["# Results", "", "Written by `bench/summary.py`; do not edit. Everything is divided by the value of Blood v0.0.25: below 1 needs less. Medians of 5 to 14 runs in turns on machines of GitHub Actions, "
           "which share their processors with others: a few percent mean nothing. Each number is the geometric mean of the commands of a tool, with the smallest and the largest.", "",
           "- **Published** commands are those of `benchmarks/workloads`. The agents that wrote the ports could read them, and made the ports faster with them in view.",
           "- **Held back** commands (`HELD` in `bench/inputs.py`) were kept from them until the ports were finished.",
           "- *Checked* is Grace with `--checked-arith`, which stops on overflow as Blood and Heme do. The other columns of Grace are without it, as Grace builds releases.", ""]
    for key, d in data.items():
        rows, total = d["results"], collections.defaultdict(list)
        out += [f"## {SYSTEMS[key]} ({', '.join(d['cpus'])})", "", "| Tool | Heme, CPU | Grace, CPU | Checked, CPU | Grace, time | Grace, memory | Held back: Heme, CPU | Held back: Grace, CPU | Size, Heme | Size, Grace |", "|---|---|---|---|---|---|---|---|---|---|"]
        for t in tools:
            cols = [ratios(rows, t, "published", "heme", "cpu"), ratios(rows, t, "published", "grace", "cpu"), ratios(rows, t, "published", "checked", "cpu"), ratios(rows, t, "published", "grace", "wall"),
                    ratios(rows, t, "published", "grace", "rss"), ratios(rows, t, "held", "heme", "cpu"), ratios(rows, t, "held", "grace", "cpu")]
            s = d["sizes"][t]
            size = [s["heme"] / s["blood"], s["grace"] / s["blood"]]
            for i, v in enumerate([mean(c) for c in cols] + size):
                total[i] += [v] if v is not None else []
            out.append(f"| {t} | " + " | ".join(cell(c) if i in (1, 6) and c else number(mean(c)) for i, c in enumerate(cols)) + f" | {size[0]:.2f} | {size[1]:.2f} |")
        out += ["| **Mean of the tools** | " + " | ".join(f"**{number(mean(total[i]))}**" for i in range(9)) + " |", ""]
        if bad := [f"`{r['tool']} {r['name']}`" for r in rows if not all(r["same"].values())]:
            out += ["Left out, because the output differs from that of Blood: " + ", ".join(bad) + ".", ""]
    out += ["## Every command", "", "CPU time of Blood in ms and of the others divided by it, then peak memory in MiB of Blood and Grace, on " + SYSTEMS["macos-arm64"] + ".", "",
            "| Tool | Set | Command | Blood | Heme | Grace | Checked | Memory, Blood | Memory, Grace |", "|---|---|---|---:|---:|---:|---:|---:|---:|"]
    for r in first["results"]:
        v, b = r["values"], r["values"]["blood"]
        name = r["name"].replace("|", "\\|").replace("`", "'")
        out.append(f"| {r['tool']} | {r['kind']} | `{name}` | {b['cpu']:.1f} | " + " | ".join(number(v[w]["cpu"] / b["cpu"]) if r["same"][w] else "differs" for w in ("heme", "grace", "checked")) + f" | {b['rss']:.0f} | {v['grace']['rss']:.0f} |")
    (HERE.parent / "RESULTS.md").write_text("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
