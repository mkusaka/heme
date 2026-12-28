"""Bar charts as SVG for summary.py. GitHub shows them as images, so they load no fonts and run no scripts."""
from dataclasses import dataclass
from html import escape

PAPER, INK, MUTED, HEME, BLOOD = "#f6f3ec", "#111111", "#6b665e", "#111111", "#d92626"
SANS = "Inter, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace"
EDGE, HEAD, PITCH, BAR, FOOT = 48, 178, 70, 18, 78
# A character of the labels inside of the bars, at 12 px. Fonts differ a little, so this is on the wide side.
CHAR = 7.6


@dataclass
class Pair:
    heme: float
    blood: float
    heme_label: str
    blood_label: str


def text(x, y, s, size, color=INK, font=SANS, weight=400, anchor="start"):
    return (f'<text x="{x:g}" y="{y:g}" font-family="{font}" font-size="{size}" font-weight="{weight}" fill="{color}" '
            f'text-anchor="{anchor}">{s}</text>')


def change(pair):
    """How much less, or more, Heme needs. A difference that rounds to nothing is gray."""
    percent = round((pair.heme / pair.blood - 1) * 100)
    if percent == 0:
        return "0%", MUTED
    return (f"\u2212{-percent}%", INK) if percent < 0 else (f"+{percent}%", BLOOD)


def bar(x, y, length, color, label):
    out = f'<rect x="{x:g}" y="{y:g}" width="{max(length, 2):.1f}" height="{BAR}" fill="{color}"/>'
    inside = len(label) * CHAR + 16 <= length
    at = x + length - 8 if inside else x + length + 8
    return out + text(round(at, 1), y + 13, escape(label), 12, PAPER if inside else INK, MONO, 600, "end" if inside else "start")


def chart(title, subtitle, versions, panels, rows, footer):
    """`rows` are names with one pair of bars, or None, for each panel. Each pair has its own scale: the longer bar is full."""
    gap = 36
    width = 800 if len(panels) == 1 else 1040
    plot = (width - 2 * EDGE - gap * (len(panels) - 1)) / len(panels)
    height = HEAD + len(rows) * PITCH + FOOT
    label = f"{title} against Blood. {subtitle}. " + "; ".join(
        f"{name}: " + ", ".join(f"{panel} {change(p)[0]}" for panel, p in zip(panels, pairs) if p) for name, pairs in rows)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img" '
           f'aria-label="{escape(label)}">', f'<rect width="{width}" height="{height}" fill="{PAPER}"/>',
           text(EDGE - 2, 92, f'{escape(title)}<tspan font-size="30" font-weight="500" fill="{MUTED}" dx="12">vs</tspan>'
                f'<tspan fill="{BLOOD}" dx="12">Blood</tspan>', 60, weight=800),
           text(EDGE, 128, escape(subtitle), 15, MUTED)]
    legend = "".join(f'<tspan font-size="20" fill="{color}" dx="{dx}">\u25a0</tspan><tspan dx="6">{escape(name)}</tspan>'
                     for name, color, dx in ((versions[0], HEME, 0), (versions[1], BLOOD, 18)))
    out.append(text(width - EDGE, 128, legend, 14, weight=600, anchor="end"))
    lefts = [EDGE + i * (plot + gap) for i in range(len(panels))]
    out += [text(x, 168, escape(panel), 13, MUTED, MONO, 600) for x, panel in zip(lefts, panels)]
    for i, (name, pairs) in enumerate(rows):
        y = HEAD + 24 + i * PITCH
        out.append(text(EDGE, y, escape(name), 16, weight=700))
        for x, pair in zip(lefts, pairs):
            if not pair:
                out.append(text(x, y + 9 + BAR, "not measured", 12, MUTED, MONO))
                continue
            full = max(pair.heme, pair.blood)
            said, color = change(pair)
            out += [text(x + plot, y, said, 16, color, weight=700, anchor="end"),
                    bar(x, y + 8, plot * pair.heme / full, HEME, pair.heme_label),
                    bar(x, y + 8 + BAR + 3, plot * pair.blood / full, BLOOD, pair.blood_label)]
    out += [text(EDGE, height - 46 + 18 * i, escape(line), 12, MUTED, MONO) for i, line in enumerate(footer)]
    return "\n".join([*out, "</svg>"]) + "\n"
