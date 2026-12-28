"""Bar charts as SVG for summary.py. GitHub shows them as images, so they load no fonts and run no scripts."""
from dataclasses import dataclass
from html import escape

PAPER, INK, MUTED, HEME, BLOOD = "#f6f3ec", "#111111", "#6b665e", "#111111", "#d92626"
SANS = "Inter, -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, 'SF Mono', Menlo, Consolas, 'DejaVu Sans Mono', monospace"
EDGE, HEAD, PITCH, BAR, FOOT = 48, 178, 80, 20, 56
# A character of the labels inside of the bars, at 12 px. Fonts differ a little, so this is on the wide side.
CHAR = 7.6


@dataclass
class Row:
    name: str
    note: str
    heme: float
    blood: float
    heme_label: str
    blood_label: str


def text(x, y, s, size, color=INK, font=SANS, weight=400, anchor="start"):
    return (f'<text x="{x:g}" y="{y:g}" font-family="{font}" font-size="{size}" font-weight="{weight}" fill="{color}" '
            f'text-anchor="{anchor}">{s}</text>')


def change(row):
    """How much less, or more, Heme needs. A difference that rounds to nothing is gray."""
    percent = round((row.heme / row.blood - 1) * 100)
    if percent == 0:
        return "0%", MUTED
    return (f"\u2212{-percent}%", INK) if percent < 0 else (f"+{percent}%", BLOOD)


def bar(x, y, length, color, label):
    out = f'<rect x="{x:g}" y="{y:g}" width="{max(length, 2):.1f}" height="{BAR}" fill="{color}"/>'
    inside = len(label) * CHAR + 16 <= length
    at = x + length - 8 if inside else x + length + 8
    return out + text(round(at, 1), y + 14, escape(label), 12, PAPER if inside else INK, MONO, 600, "end" if inside else "start")


def chart(title, subtitle, versions, rows, footer, columns=1):
    """`rows` go down the first column and then the next. Each pair of bars has its own scale: the longer one is full."""
    width = 800 if columns == 1 else 1040
    gap = 56
    plot = (width - 2 * EDGE - gap * (columns - 1)) / columns
    deep = -(-len(rows) // columns)
    height = HEAD + deep * PITCH + FOOT
    label = f"{title} against Blood. {subtitle}. " + "; ".join(f"{r.name} {change(r)[0]}" for r in rows)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" role="img" '
           f'aria-label="{escape(label)}">', f'<rect width="{width}" height="{height}" fill="{PAPER}"/>',
           text(EDGE - 2, 92, f'{escape(title)}<tspan font-size="30" font-weight="500" fill="{MUTED}" dx="12">vs</tspan>'
                f'<tspan fill="{BLOOD}" dx="12">Blood</tspan>', 60, weight=800),
           text(EDGE, 128, escape(subtitle), 15, MUTED)]
    legend = "".join(f'<tspan font-size="20" fill="{color}" dx="{dx}">\u25a0</tspan><tspan dx="6">{escape(name)}</tspan>'
                     for name, color, dx in ((versions[0], HEME, 0), (versions[1], BLOOD, 18)))
    out.append(text(width - EDGE, 128, legend, 14, weight=600, anchor="end"))
    for i, row in enumerate(rows):
        x, y = EDGE + (i // deep) * (plot + gap), HEAD + (i % deep) * PITCH
        full = max(row.heme, row.blood)
        said, color = change(row)
        out += [text(x, y, f'{escape(row.name)}<tspan font-family="{MONO}" font-size="12" font-weight="400" fill="{MUTED}" dx="10">'
                     f'{escape(row.note)}</tspan>', 18, weight=700),
                text(x + plot, y, said, 20, color, weight=700, anchor="end"),
                bar(x, y + 9, plot * row.heme / full, HEME, row.heme_label),
                bar(x, y + 9 + BAR + 3, plot * row.blood / full, BLOOD, row.blood_label)]
    out += [text(EDGE, height - 26, escape(footer), 12, MUTED, MONO), "</svg>"]
    return "\n".join(out) + "\n"
